use super::desc::*;
use super::resource::*;
use super::*;
use crate::mac::appkit::ui;
use crate::mac::vr::{self, Headset};
use crate::words::say;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Flag {
    kind: i32,
    next: usize,
    on: u32,
    more: u32,
    third: u32,
}

const F10: &[usize] = &[
    1, 2, 3, 6, 7, 9, 10, 11, 12, 13, 17, 18, 19, 22, 23, 25, 26, 28, 29, 31, 32, 33, 34, 35, 36,
    37, 38, 40, 41,
];

const F11: &[usize] = &[0, 1, 11];
const F12: &[usize] = &[0, 1, 2, 3, 7, 8, 9, 14, 29, 31, 33, 35, 36, 37, 38, 44, 45];
const F13: &[usize] = &[0, 5, 6, 9, 12, 13, 14];
const F14: &[usize] = &[11, 12, 13, 15, 16];
const DS3: &[usize] = &[1, 2, 14];

const VULKAN_1_3: u32 = 1 << 22 | 3 << 12;
const VULKAN_1_4: u32 = 1 << 22 | 4 << 12;

const DIVISOR: i32 = 1000190002;
const PART_OF_1_4: &[(&str, i32, bool)] = &[
    ("VK_KHR_vertex_attribute_divisor", DIVISOR, true),
    ("VK_KHR_maintenance5", 1000470000, true),
    ("VK_KHR_maintenance6", 1000545000, false),
    ("VK_KHR_index_type_uint8", 1000265000, false),
];

fn newest_wanted() -> u32 {
    match std::env::var("YX_VULKAN").as_deref() {
        Ok("1.3") => VULKAN_1_3,
        _ => VULKAN_1_4,
    }
}

const EXTS: &[(&str, i32, bool)] = &[
    (HEAP, 1000135009, false),
    ("VK_KHR_swapchain", 0, true),
    ("VK_EXT_extended_dynamic_state3", 0, true),
    ("VK_EXT_depth_clip_enable", 1000102000, true),
    ("VK_KHR_pipeline_binary", 1000483000, false),
    ("VK_KHR_unified_image_layouts", 1000527000, false),
    ("VK_KHR_swapchain_maintenance1", 1000275000, true),
    ("VK_KHR_present_id2", 1000479002, false),
    ("VK_KHR_present_wait2", 1000480001, false),
    (
        "VK_EXT_dynamic_rendering_unused_attachments",
        1000499000,
        false,
    ),
    ("VK_EXT_memory_budget", 0, false),
    ("VK_EXT_external_memory_host", 0, false),
    ("VK_KHR_pipeline_library", 0, false),
    ("VK_KHR_robustness2", ROBUST, false),
    ("VK_EXT_graphics_pipeline_library", 1000320000, false),
];

const ROBUST: i32 = 1000286000;
const HEAP: &str = "VK_EXT_descriptor_heap";

const SETS: &[usize] = &[11, 12, 21, 22, 24, 25, 26, 27, 29];

unsafe extern "C" fn report(_: u32, _: u32, d: usize, _: usize) -> u32 {
    eprintln!("vulkan: {}", astr(read_at::<usize>(d + 40) as *const u8));
    0
}

const SHARED: u32 = 1;
const OWN: u32 = 2;

fn switch(name: &str) -> Option<bool> {
    match std::env::var(name).as_deref() {
        Ok("on" | "1") => Some(true),
        Ok("off" | "0") => Some(false),
        _ => None,
    }
}

fn shares_memory(kind: u32) -> bool {
    switch("YX_UNIFIED")
        .or_else(|| switch("YX_SHARED_MEMORY"))
        .unwrap_or(kind == SHARED)
}

fn there(list: &[vk::ExtensionProperties], name: &str) -> bool {
    unsafe { list.iter().any(|e| astr(e.name.as_ptr()) == name) }
}

unsafe fn instance(check: bool, headset: Option<&Headset>) -> Result<usize, String> {
    if !vk::load() {
        return Err("no Vulkan driver".into());
    }
    let mut number = 0;
    vk::EnumerateInstanceExtensionProperties(0, &mut number, std::ptr::null_mut());
    let mut extension_properties = vec![vk::ExtensionProperties::default(); number as usize];
    vk::EnumerateInstanceExtensionProperties(0, &mut number, extension_properties.as_mut_ptr());
    let mut names = vec![];
    let newer = there(&extension_properties, "VK_KHR_surface_maintenance1");
    for e in [
        "VK_KHR_surface",
        "VK_KHR_wayland_surface",
        "VK_KHR_xlib_surface",
        "VK_KHR_get_surface_capabilities2",
        if newer {
            "VK_KHR_surface_maintenance1"
        } else {
            "VK_EXT_surface_maintenance1"
        },
        "VK_EXT_debug_utils",
    ] {
        if there(&extension_properties, e) && (check || e != "VK_EXT_debug_utils") {
            names.push(c_string(e));
        }
    }
    for extension in headset.iter().flat_map(|h| &h.instance_extensions) {
        if there(&extension_properties, extension) {
            names.push(c_string(extension));
        }
    }
    let app = vk::ApplicationInfo {
        name: c_string("yx"),
        engine: c_string("yx"),
        api: newest_wanted(),
        ..Default::default()
    };
    let layers = [c_string("VK_LAYER_KHRONOS_validation")];
    let mut inst = 0;
    let i = vk::InstanceCreateInfo {
        app: &app,
        layer_count: check as u32,
        layers: layers.as_ptr(),
        ext_count: names.len() as u32,
        exts: names.as_ptr(),
        ..Default::default()
    };
    let result = vk::CreateInstance(&i, 0, &mut inst);
    if result != 0 {
        return Err(format!("Vulkan does not start ({result})"));
    }
    vk::load_instance(inst);
    drivers::all_welcome();
    if check {
        let mut h = 0;
        vk::CreateDebugUtilsMessengerEXT(
            inst,
            &vk::DebugUtilsMessengerCreateInfoEXT {
                severity: 0x1100,
                kind: 7,
                call: report as *const () as usize,
                ..Default::default()
            },
            0,
            &mut h,
        );
    }
    Ok(inst)
}

unsafe fn usable_cards(inst: usize) -> Vec<(usize, vk::PhysicalDeviceProperties)> {
    let mut n = 0;
    vk::EnumeratePhysicalDevices(inst, &mut n, std::ptr::null_mut());
    let mut cards = vec![0; n as usize];
    vk::EnumeratePhysicalDevices(inst, &mut n, cards.as_mut_ptr());

    let soft = std::env::var_os("YX_VK_SOFT").is_some();
    let mut good: Vec<_> = cards
        .into_iter()
        .map(|card| {
            let mut properties = vk::PhysicalDeviceProperties2::default();
            vk::GetPhysicalDeviceProperties2(card, &mut properties);
            (card, properties.p)
        })
        .filter(|(_, card)| card.api >= VULKAN_1_3)
        .filter(|(_, card)| matches!(card.kind, SHARED | OWN) || soft)
        .collect();
    good.sort_by_key(|(_, card)| card.kind != OWN);
    good
}

fn own_memory(memory: &vk::PhysicalDeviceMemoryProperties) -> u64 {
    let most = memory.heaps[..memory.heap_count as usize]
        .iter()
        .filter(|heap| heap.flags & 1 != 0)
        .map(|heap| heap.size)
        .max()
        .unwrap_or(0);
    let cap = std::env::var("YX_CARD_MEMORY")
        .ok()
        .and_then(|bytes| bytes.parse::<u64>().ok())
        .map(|megabytes| megabytes << 20);
    cap.map_or(most, |cap| most.min(cap))
}

unsafe fn open() -> Option<Gpu> {
    let no = |why: &str| {
        eprintln!("yx: Vulkan: {why}");
        None::<Gpu>
    };
    let check = std::env::var_os("YX_VK_CHECK").is_some_and(|v| v != "0");
    let headset = vr::headset();
    let inst = match instance(check, headset) {
        Ok(inst) => inst,
        Err(why) => return no(&why),
    };
    if ui::x11::on().is_some() && !layer::driver_knows_this_desktop() {
        return no("this graphics driver was made without X11");
    }
    let mut cards = usable_cards(inst);
    if let Some(card) = headset.and_then(|headset| headset.card(inst)) {
        cards.sort_by_key(|(phys, _)| *phys != card);
    }
    'card: for (phys, physical_device_properties) in cards {
        let mut n = 0;
        vk::EnumerateDeviceExtensionProperties(phys, 0, &mut n, std::ptr::null_mut());
        let mut list = vec![vk::ExtensionProperties::default(); n as usize];
        vk::EnumerateDeviceExtensionProperties(phys, 0, &mut n, list.as_mut_ptr());
        let name = astr(physical_device_properties.name.as_ptr());

        let heaps = std::env::var("YX_HEAP").as_deref() != Ok("off");
        let real = |n: &str| {
            [n.to_string(), n.replacen("KHR", "EXT", 1)]
                .into_iter()
                .find(|n| there(&list, n) && (heaps || n != HEAP))
        };
        let new = physical_device_properties.api.min(newest_wanted()) >= VULKAN_1_4;
        let wanted = [EXTS, if new { &[] } else { PART_OF_1_4 }].concat();
        let mut flags: Vec<Flag> = wanted
            .iter()
            .filter(|e| e.1 != 0 && real(e.0).is_some())
            .map(|e| Flag {
                kind: e.1,
                ..Default::default()
            })
            .collect();
        let mut next = 0;
        for f in &mut flags {
            f.next = next;
            next = f as *mut Flag as usize;
        }
        let mut features = vk::PhysicalDeviceExtendedDynamicState3FeaturesEXT {
            next,
            ..Default::default()
        };
        let mut f14 = vk::PhysicalDeviceVulkan14Features {
            next: &raw mut features as usize,
            ..Default::default()
        };
        let mut f13 = vk::PhysicalDeviceVulkan13Features {
            next: if new {
                &raw mut f14 as usize
            } else {
                &raw mut features as usize
            },
            ..Default::default()
        };
        let mut f12 = vk::PhysicalDeviceVulkan12Features {
            next: &raw mut f13 as usize,
            ..Default::default()
        };
        let mut f11 = vk::PhysicalDeviceVulkan11Features {
            next: &raw mut f12 as usize,
            ..Default::default()
        };
        let mut physical_device_features2 = vk::PhysicalDeviceFeatures2 {
            next: &raw mut f11 as usize,
            ..Default::default()
        };
        vk::GetPhysicalDeviceFeatures2(phys, &mut physical_device_features2);

        fn only(f: &mut [u32], w: &[usize]) {
            for (i, value) in f.iter_mut().enumerate() {
                if !w.contains(&i) {
                    *value = 0;
                }
            }
        }
        let heap = flags.iter().any(|x| x.kind == EXTS[0].1 && x.on != 0);
        if !heap
            && (physical_device_properties.limits.push < 256 || SETS.iter().any(|i| f12.f[*i] == 0))
        {
            no(&format!(
                "{name}: the driver has neither descriptor heaps nor large descriptor sets"
            ));
            continue;
        }
        only(&mut physical_device_features2.f, F10);
        only(&mut f11.f, F11);
        only(&mut f12.f, &[F12, if heap { &[] } else { SETS }].concat());
        only(&mut f13.f, F13);
        only(&mut f14.f, F14);
        only(&mut features.f, DS3);
        for x in &mut flags {
            if x.kind == DIVISOR {
                x.on &= x.more;
            }
            x.more = if x.kind == DIVISOR { x.on } else { 0 };
            if x.kind == ROBUST {
                x.on = 0;
            }
        }
        let on = |n: &str| {
            wanted.iter().find(|e| e.0 == n).is_some_and(|e| {
                real(n).is_some()
                    && (e.1 == 0 || flags.iter().any(|x| x.kind == e.1 && x.on | x.third != 0))
            })
        };
        if let Some(e) = wanted.iter().find(|e| e.2 && !on(e.0)) {
            no(&format!("{name}: the driver has no {}", e.0));
            continue;
        }
        for (v, w) in [
            (&f12.f[..], &[31, 33, 36, 37, 38][..]),
            (&f13.f[..], &[9, 12, 14]),
            (&f14.f[..], if new { &[11, 12, 15] } else { &[] }),
            (&features.f[..], DS3),
            (
                &physical_device_features2.f[..],
                &[2, 3, 11, 19, 31, 32, 40],
            ),
        ] {
            if w.iter().any(|i| v[*i] == 0) {
                no(&format!("{name}: the driver lacks something we need"));
                continue 'card;
            }
        }
        let mut names: Vec<String> = wanted
            .iter()
            .filter(|e| on(e.0))
            .map(|e| real(e.0).unwrap())
            .collect();
        for extension in headset.iter().flat_map(|h| &h.device_extensions) {
            if there(&list, extension) && !names.contains(extension) {
                names.push(extension.clone());
            }
        }
        let exts: Vec<usize> = names.iter().map(|name| c_string(name)).collect();
        let one = 1f32;
        let info = vk::DeviceQueueCreateInfo {
            count: 1,
            priorities: &one,
            ..Default::default()
        };
        let mut dev = 0;
        let r = vk::CreateDevice(
            phys,
            &vk::DeviceCreateInfo {
                next: &raw const physical_device_features2 as usize,
                queue_count: 1,
                queues: &info,
                ext_count: exts.len() as u32,
                exts: exts.as_ptr(),
                ..Default::default()
            },
            0,
            &mut dev,
        );
        if r != 0 {
            no(&format!("{name} cannot be opened ({r})"));
            continue;
        }
        vk::load_device(inst, dev);
        let mut queue = 0;
        vk::GetDeviceQueue(dev, 0, 0, &mut queue);
        let mut properties = vk::PhysicalDeviceDescriptorHeapPropertiesEXT::default();
        let mut physical_device_properties2 = vk::PhysicalDeviceProperties2 {
            next: if heap {
                &raw mut properties as usize
            } else {
                0
            },
            ..Default::default()
        };
        vk::GetPhysicalDeviceProperties2(phys, &mut physical_device_properties2);
        let mut m = vk::PhysicalDeviceMemoryProperties2::default();
        vk::GetPhysicalDeviceMemoryProperties2(phys, &mut m);
        let m = m.p;
        let vram = own_memory(&m);

        let types = |sets: &[(u32, u32, u64)]| {
            let mut v: Vec<u32> = vec![];
            for (w, not, min) in sets {
                for i in 0..m.type_count {
                    let memory_type = m.types[i as usize];
                    if memory_type.flags & w == *w
                        && memory_type.flags & not == 0
                        && memory_type.flags & !15 == 0
                        && m.heaps[memory_type.heap as usize].size >= *min
                        && !v.contains(&i)
                    {
                        v.push(i);
                    }
                }
            }
            v
        };

        let large = if std::env::var("YX_BAR").as_deref() == Ok("off") {
            !0
        } else {
            1 << 30
        };
        let main_memory = types(&[(14, 1, 0), (14, 0, 0), (6, 1, 0), (6, 0, 0)]);
        let pools = [
            (
                memory::Kind::Device,
                types(&[(1, 2, 0), (1, 0, 0), (0, 0, 0)]),
            ),
            (
                memory::Kind::Bar,
                types(&[(7, 0, large), (6, 9, 0), (6, 0, 0)]),
            ),
            (memory::Kind::Host, main_memory.clone()),
            (
                memory::Kind::Image,
                types(&[(1, 2, 0), (1, 0, 0), (0, 0, 0)]),
            ),
            (
                memory::Kind::Window,
                types(&[(7, 0, 0), (6, 9, 0), (6, 0, 0)]),
            ),
            (memory::Kind::Large, main_memory),
        ];
        let bar = m.types[pools[1].1[0] as usize].flags & 1 != 0;
        let bart = pools[1].1[0];
        let raw = |size: u64| -> Option<(u64, usize)> {
            let (mut b, mut mem, mut map) = (0, 0, 0);
            let i = vk::BufferCreateInfo {
                size,
                usage: 0x1002_0000,
                ..Default::default()
            };
            if vk::CreateBuffer(dev, &i, 0, &mut b) != 0 {
                return None;
            }
            let mut memory_requirements = vk::MemoryRequirements::default();
            vk::GetBufferMemoryRequirements(dev, b, &mut memory_requirements);
            let f = vk::MemoryAllocateFlagsInfo {
                flags: 2,
                ..Default::default()
            };
            let kind = (0..m.type_count)
                .filter(|i| {
                    let f = m.types[*i as usize].flags;
                    memory_requirements.types >> i & 1 != 0 && f & 6 == 6 && f & !15 == 0
                })
                .min_by_key(|i| {
                    let f = m.types[*i as usize].flags;
                    (*i != bart, f & 1 == 0, f & 8 != 0)
                })?;
            if vk::AllocateMemory(
                dev,
                &vk::MemoryAllocateInfo {
                    next: &raw const f as usize,
                    size: memory_requirements.size,
                    kind,
                    ..Default::default()
                },
                0,
                &mut mem,
            ) != 0
            {
                return None;
            }
            vk::BindBufferMemory(dev, b, mem, 0);
            vk::MapMemory(dev, mem, 0, !0, 0, &mut map);
            Some((
                vk::GetBufferDeviceAddress(
                    dev,
                    &vk::BufferDeviceAddressInfo {
                        buffer: b,
                        ..Default::default()
                    },
                ),
                map,
            ))
        };
        let heaps = if heap {
            Heaps::new(&properties, raw)?
        } else {
            Heaps::classic(dev)?
        };
        let has = Has {
            binary: on("VK_KHR_pipeline_binary"),
            present_wait: on("VK_KHR_present_id2") && on("VK_KHR_present_wait2"),
            null: on("VK_KHR_robustness2"),
            layouts: track::wanted(physical_device_properties.vendor),
            budget: on("VK_EXT_memory_budget"),
            ..Default::default()
        };
        let driver = Hash::new()
            .bytes(&physical_device_properties.uuid)
            .bytes(&physical_device_properties.driver.to_le_bytes())
            .bytes(&physical_device_properties.device.to_le_bytes())
            .bytes(&[heap as u8])
            .end();
        return Some(Gpu {
            inst,
            phys,
            dev,
            queue,
            name,
            id: (physical_device_properties.vendor as u64) << 32
                | physical_device_properties.device as u64,
            driver,
            limits: physical_device_properties.limits,
            memory: m,
            vram,
            shares_memory: shares_memory(physical_device_properties.kind),
            bar,
            pools: pools.map(|(k, t)| Mutex::new(memory::Pool::new(k, t))),
            heaps,
            zero: 0,
            zero_buffer: 0,
            zero_off: 0,
            has,
        });
    }
    None
}

fn c_string(s: &str) -> usize {
    std::ffi::CString::new(s).unwrap().into_raw() as usize
}

pub fn card_name() -> Option<String> {
    unsafe { open().map(|gpu| gpu.name) }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub name: String,
    pub shares_memory: bool,
    pub memory: u64,
    pub driver: String,
}

pub fn card() -> Option<Card> {
    unsafe {
        let inst = instance(false, None).ok()?;
        let (card, properties) = usable_cards(inst).into_iter().next()?;
        let mut memory = vk::PhysicalDeviceMemoryProperties2::default();
        vk::GetPhysicalDeviceMemoryProperties2(card, &mut memory);
        let mut driver = vk::PhysicalDeviceDriverProperties::default();
        let mut all = vk::PhysicalDeviceProperties2 {
            next: &raw mut driver as usize,
            ..Default::default()
        };
        vk::GetPhysicalDeviceProperties2(card, &mut all);
        let (name, info) = (astr(driver.name.as_ptr()), astr(driver.info.as_ptr()));
        let (major, minor) = (properties.api >> 22 & 127, properties.api >> 12 & 1023);
        Some(Card {
            driver: format!("{name} {info}, Vulkan {major}.{minor}"),
            name: astr(properties.name.as_ptr()),
            shares_memory: shares_memory(properties.kind),
            memory: own_memory(&memory.p),
        })
    }
}

static OBJECT: AtomicUsize = AtomicUsize::new(0);

pub fn object() -> Id {
    OBJECT.load(Relaxed)
}

pub fn device() -> Id {
    static O: std::sync::Once = std::sync::Once::new();
    O.call_once(|| unsafe {
        if std::env::var("YX_METAL").as_deref() == Ok("0") {
            return;
        }
        let Some(gpu) = open() else {
            if crate::mac::appkit::door::launched() {
                crate::mac::misc::tell(
                    &say!("Roblox is using OpenGL"),
                    &say!(
                        "Vulkan, the faster way, needs a newer graphics driver: at least NVIDIA 550 \
                         or Mesa 24.0."
                    ),
                );
            }
            return;
        };
        let g = Box::leak(Box::new(gpu));
        GPU = g;
        let Some(buffer) = memory::buffer(memory::Kind::Bar, 2 * ZEROS, 256) else {
            return;
        };
        std::ptr::write_bytes(buffer.map() as *mut u8, 0, 2 * ZEROS as usize);
        g.zero = buffer.addr();
        g.zero_buffer = buffer.block_of().buffer;
        g.zero_off = buffer.off;
        g.has.d24s8 = format::abilities(129) & 0x200 != 0;
        GPU = g;
        g.heaps.empty();
        live::start();
        OBJECT.store(make("YXMetalDevice", ()), Release);
    });
    object()
}

pub fn protocols() {
    for (c, path) in [
        ("YXMetalDevice", "MTLDevice"),
        ("YXMetalBuffer", "MTLBuffer"),
        ("YXMetalTexture", "MTLTexture"),
        ("YXMetalQueue", "MTLCommandQueue"),
        ("YXMetalCommandBuffer", "MTLCommandBuffer"),
        ("YXMetalLibrary", "MTLLibrary"),
        ("YXMetalFunction", "MTLFunction"),
        ("YXMetalEvent", "MTLSharedEvent"),
        ("YXMetalDrawable", "CAMetalDrawable"),
    ] {
        adopt(c, &[path]);
    }
}

fn family(f: usize) -> bool {
    matches!(f, 3001..=3003 | 2001 | 2002)
}

unsafe extern "C" fn default_device() -> Id {
    objc_retain(device())
}

unsafe extern "C" fn all_devices() -> Id {
    let d = device();
    let object = class("NSArray");
    objc_retain(if d == 0 {
        msg!(object, "array", () -> Id)
    } else {
        msg!(object, "arrayWithObject:", (Id) -> Id, d)
    })
}

pub fn list(map: &mut HashMap<&'static str, usize>) {
    for (name, f) in [
        (
            "MTLCreateSystemDefaultDevice",
            default_device as *const () as usize,
        ),
        ("MTLCopyAllDevices", all_devices as *const () as usize),
    ] {
        map.insert(name, f);
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SizeAlign(usize, usize);

crate::classes! {
    class YXMetalDevice: NSObject [()] {
        - "name" "@@:"
        fn(me: Id, s: Sel) -> Id {
            string(&gpu().name)
        }

        - "registryID" "Q@:"
        fn(me: Id, s: Sel) -> u64 {
            gpu().id
        }

        - "isLowPower" "c@:"
        fn(me: Id, s: Sel) -> bool {
            gpu().shares_memory
        }

        - "isHeadless" "c@:"
        fn(me: Id, s: Sel) -> bool {
            false
        }

        - "isRemovable" "c@:"
        fn(me: Id, s: Sel) -> bool {
            false
        }

        - "hasUnifiedMemory" "c@:"
        fn(me: Id, s: Sel) -> bool {
            gpu().shares_memory
        }

        - "location" "Q@:"
        fn(me: Id, s: Sel) -> usize {
            const BUILT_IN: usize = 0;
            const IN_A_SLOT: usize = 1;
            if gpu().shares_memory {
                BUILT_IN
            } else {
                IN_A_SLOT
            }
        }

        - "locationNumber" "Q@:"
        fn(me: Id, s: Sel) -> usize {
            0
        }

        - "recommendedMaxWorkingSetSize" "Q@:"
        fn(me: Id, s: Sel) -> u64 {
            static SIZE: OnceLock<u64> = OnceLock::new();
            *SIZE.get_or_init(|| {
                let vram = gpu().vram;
                let most = if gpu().shares_memory { vram / 2 } else { vram };
                memory::room().map_or(most, |room| room.budget.clamp(most / 2, most))
            })
        }

        - "currentAllocatedSize" "Q@:"
        fn(me: Id, s: Sel) -> u64 {
            memory::used()
        }

        - "maxBufferLength" "Q@:"
        fn(me: Id, s: Sel) -> usize {
            (gpu().vram / 2).min(4 << 30) as usize
        }

        - "maxThreadsPerThreadgroup" "{?=QQQ}@:"
        fn(me: Id, s: Sel) -> Size {
            let group_size = gpu().limits.group_size;
            Size {
                w: group_size[0] as usize,
                h: group_size[1] as usize,
                depth: group_size[2] as usize,
            }
        }

        - "maxThreadgroupMemoryLength" "Q@:"
        fn(me: Id, s: Sel) -> usize {
            gpu().limits.shared as usize
        }

        - "maxArgumentBufferSamplerCount" "Q@:"
        fn(me: Id, s: Sel) -> usize {
            16
        }

        - "argumentBuffersSupport" "Q@:"
        fn(me: Id, s: Sel) -> usize {
            0
        }

        - "readWriteTextureSupport" "Q@:"
        fn(me: Id, s: Sel) -> usize {
            2
        }

        - "isDepth24Stencil8PixelFormatSupported" "c@:"
        fn(me: Id, s: Sel) -> bool {
            gpu().has.d24s8
        }

        - "areProgrammableSamplePositionsSupported" "c@:"
        fn(me: Id, s: Sel) -> bool {
            false
        }

        - "areRasterOrderGroupsSupported" "c@:"
        fn(me: Id, s: Sel) -> bool {
            false
        }

        - "supportsShaderBarycentricCoordinates" "c@:"
        fn(me: Id, s: Sel) -> bool {
            false
        }

        - "supportsFunctionPointers" "c@:"
        fn(me: Id, s: Sel) -> bool {
            false
        }

        - "supportsDynamicLibraries" "c@:"
        fn(me: Id, s: Sel) -> bool {
            false
        }

        - "supportsRaytracing" "c@:"
        fn(me: Id, s: Sel) -> bool {
            false
        }

        - "supports32BitFloatFiltering" "c@:"
        fn(me: Id, s: Sel) -> bool {
            format::abilities(109) & 0x1000 != 0
        }

        - "supports32BitMSAA" "c@:"
        fn(me: Id, s: Sel) -> bool {
            true
        }

        - "supportsBCTextureCompression" "c@:"
        fn(me: Id, s: Sel) -> bool {
            format::abilities(133) & 1 != 0
        }

        - "supportsQueryTextureLOD" "c@:"
        fn(me: Id, s: Sel) -> bool {
            true
        }

        - "supportsPullModelInterpolation" "c@:"
        fn(me: Id, s: Sel) -> bool {
            false
        }

        - "supportsFamily:" "c@:q"
        fn(me: Id, s: Sel, f: usize) -> bool {
            family(f)
        }

        - "supportsFeatureSet:" "c@:Q"
        fn(me: Id, s: Sel, f: usize) -> bool {
            matches!(f, 10000 | 10001 | 10002 | 10003 | 10004 | 10005)
        }

        - "supportsTextureSampleCount:" "c@:Q"
        fn(me: Id, s: Sel, n: usize) -> bool {
            let l = &gpu().limits;
            n.is_power_of_two() && n <= 8 && l.color_samples & l.depth_samples & n as u32 != 0
        }

        - "supportsRasterizationRateMapWithLayerCount:" "c@:Q"
        fn(me: Id, s: Sel, n: usize) -> bool {
            false
        }

        - "supportsVertexAmplificationCount:" "c@:Q"
        fn(me: Id, s: Sel, n: usize) -> bool {
            n == 1
        }

        - "supportsCounterSampling:" "c@:Q"
        fn(me: Id, s: Sel, n: usize) -> bool {
            false
        }

        - "counterSets" "@@:"
        fn(me: Id, s: Sel) -> Id {
            0
        }

        - "minimumLinearTextureAlignmentForPixelFormat:" "Q@:Q"
        fn(me: Id, s: Sel, f: usize) -> usize {
            256
        }

        - "minimumTextureBufferAlignmentForPixelFormat:" "Q@:Q"
        fn(me: Id, s: Sel, f: usize) -> usize {
            gpu().limits.texel_align.max(16) as usize
        }

        - "newCommandQueue" "@@:"
        fn(me: Id, s: Sel) -> Id {
            encode::new_queue()
        }

        - "newCommandQueueWithMaxCommandBufferCount:" "@@:Q"
        fn(me: Id, s: Sel, n: usize) -> Id {
            encode::new_queue()
        }

        - "newBufferWithLength:options:" "@@:QQ"
        fn(me: Id, s: Sel, n: usize, o: usize) -> Id {
            new_buffer(n, o)
        }

        - "newBufferWithBytes:length:options:" "@@:^vQQ"
        fn(me: Id, s: Sel, p: usize, n: usize, o: usize) -> Id {
            let buffer = new_buffer(n, if o >> 4 & 15 == 2 { 0 } else { o });
            if buffer != 0 {
                std::ptr::copy_nonoverlapping(p as *const u8, (*data_of::<Buf>(buffer)).map as *mut u8, n);
                changed(buffer, 0, n);
            }
            buffer
        }

        - "newBufferWithBytesNoCopy:length:options:deallocator:" "@@:^vQQ@?"
        fn(me: Id, s: Sel, p: usize, n: usize, o: usize, d: Id) -> Id {
            borrow(p, n, o, d)
        }

        - "newTextureWithDescriptor:" "@@:@"
        fn(me: Id, s: Sel, d: Id) -> Id {
            if d == 0 {
                0
            } else {
                new_texture(&*data_of::<TexDesc>(d))
            }
        }

        - "newTextureWithDescriptor:iosurface:plane:" "@@:@^vQ"
        fn(me: Id, s: Sel, d: Id, f: usize, p: usize) -> Id {
            once!("textures in an IOSurface are not written yet");
            0
        }

        - "newSamplerStateWithDescriptor:" "@@:@"
        fn(me: Id, s: Sel, d: Id) -> Id {
            if d == 0 {
                return 0;
            }
            let d = &*data_of::<SampDesc>(d);
            make("YXMetalSampler", Samp::new(sampler(d), d.label.clone()))
        }

        - "newDepthStencilStateWithDescriptor:" "@@:@"
        fn(me: Id, s: Sel, d: Id) -> Id {
            if d == 0 {
                0
            } else {
                pipeline::depth(&*data_of::<DepthDesc>(d))
            }
        }

        - "newHeapWithDescriptor:" "@@:@"
        fn(me: Id, s: Sel, d: Id) -> Id {
            if d == 0 {
                0
            } else {
                new_heap(&*data_of::<HeapDesc>(d))
            }
        }

        - "heapBufferSizeAndAlignWithLength:options:" "{?=QQ}@:QQ"
        fn(me: Id, s: Sel, n: usize, o: usize) -> SizeAlign {
            SizeAlign(n.next_multiple_of(256), 256)
        }

        - "heapTextureSizeAndAlignWithDescriptor:" "{?=QQ}@:@"
        fn(me: Id, s: Sel, d: Id) -> SizeAlign {
            let texture = new_texture(&*data_of::<TexDesc>(d));
            if texture == 0 {
                return SizeAlign(0, 1);
            }
            let n: usize = msg!(texture, "allocatedSize", () -> usize);
            objc_release(texture);
            SizeAlign(n, 256)
        }

        - "newFence" "@@:"
        fn(me: Id, s: Sel) -> Id {
            create(class("YXMetalFence"))
        }

        - "newEvent" "@@:"
        fn(me: Id, s: Sel) -> Id {
            create(class("YXMetalEvent"))
        }

        - "newSharedEvent" "@@:"
        fn(me: Id, s: Sel) -> Id {
            create(class("YXMetalEvent"))
        }

        - "newDefaultLibrary" "@@:"
        fn(me: Id, s: Sel) -> Id {
            let object = msg!(class("NSBundle"), "mainBundle", () -> Id);
            let p = msg!(
                object,
                "pathForResource:ofType:",
                (Id, Id) -> Id,
                cfstr("default"),
                cfstr("metallib")
            );
            if p == 0 {
                return 0;
            }
            std::fs::read(text(p)).map_or(0, |b| shader::library(&b, std::ptr::null_mut()))
        }

        - "newLibraryWithData:error:" "@@:@^@"
        fn(me: Id, s: Sel, d: Id, e: *mut Id) -> Id {
            extern "C" fn put(_: usize, _: Id, _: usize, p: *const u8, count: usize) -> bool {
                PARTS.with(|v| {
                    v.borrow_mut()
                        .extend_from_slice(unsafe { std::slice::from_raw_parts(p, count) })
                });
                true
            }

            thread_local! {
                static PARTS: std::cell::RefCell<Vec<u8>> =
                    const { std::cell::RefCell::new(vec![]) };
            }

            let Some(api) = crate::mac::api("_dispatch_data_apply").filter(|_| d != 0) else {
                error(e, "no data");
                return 0;
            };
            let object = make_block(put as *const () as usize, 0, None);
            std::mem::transmute::<usize, unsafe extern "C" fn(Id, Id) -> bool>(api)(d, object);
            objc_release(object);
            shader::library(&PARTS.with(|v| std::mem::take(&mut *v.borrow_mut())), e)
        }

        - "newLibraryWithFile:error:" "@@:@^@"
        fn(me: Id, s: Sel, p: Id, e: *mut Id) -> Id {
            match std::fs::read(text(p)) {
                Ok(b) => shader::library(&b, e),
                Err(x) => {
                    error(e, &x.to_string());
                    0
                }
            }
        }

        - "newLibraryWithURL:error:" "@@:@^@"
        fn(me: Id, s: Sel, u: Id, e: *mut Id) -> Id {
            msg!(
                me,
                "newLibraryWithFile:error:",
                (Id, *mut Id) -> Id,
                msg!(u, "path", () -> Id),
                e
            )
        }

        - "newLibraryWithSource:options:error:" "@@:@@^@"
        fn(me: Id, s: Sel, t: Id, o: Id, e: *mut Id) -> Id {
            shader::from_text(&text(t), e)
        }

        - "newLibraryWithSource:options:completionHandler:" "v@:@@@?"
        fn(me: Id, s: Sel, t: Id, o: Id, b: Id) {
            let mut e = 0;
            let object = shader::from_text(&text(t), &mut e);
            call_block!(b, (Id, Id) -> (), object, e);
            if object != 0 {
                objc_release(object);
            }
        }

        - "newRenderPipelineStateWithDescriptor:error:" "@@:@^@"
        fn(me: Id, s: Sel, d: Id, e: *mut Id) -> Id {
            if d == 0 {
                error(e, "no descriptor");
                return 0;
            }
            pipeline::pipeline(&*data_of::<PipeDesc>(d), e)
        }

        - "newRenderPipelineStateWithDescriptor:options:reflection:error:" "@@:@Q^@^@"
        fn(me: Id, s: Sel, d: Id, o: usize, r: *mut Id, e: *mut Id) -> Id {
            if !r.is_null() {
                *r = 0;
            }
            if o & 3 != 0 {
                once!("reflection of pipelines is not written yet");
            }
            pipeline::pipeline(&*data_of::<PipeDesc>(d), e)
        }

        - "newRenderPipelineStateWithDescriptor:completionHandler:" "v@:@@?"
        fn(me: Id, s: Sel, d: Id, b: Id) {
            let object = msg!(d, "copyWithZone:", (usize) -> Id, 0);
            let b = _Block_copy(b);
            sync::thread("Metal pipeline", move || {
                pooled(|| {
                    let mut e = 0;
                    let pipeline = pipeline::pipeline(&*data_of::<PipeDesc>(object), &mut e);
                    if pipeline != 0 {
                        (*data_of::<pipeline::Pipe>(pipeline)).finish();
                    }
                    call_block!(b, (Id, Id) -> (), pipeline, e);
                    objc_release(pipeline);
                    objc_release(b);
                    objc_release(object);
                })
            });
        }

        - "newComputePipelineStateWithFunction:error:" "@@:@^@"
        fn(me: Id, s: Sel, f: Id, e: *mut Id) -> Id {
            pipeline::compute_pipeline(f, Obj(0), e)
        }

        - "newComputePipelineStateWithFunction:options:reflection:error:" "@@:@Q^@^@"
        fn(me: Id, s: Sel, f: Id, o: usize, r: *mut Id, e: *mut Id) -> Id {
            if !r.is_null() {
                *r = 0;
            }
            if o & 3 != 0 {
                once!("reflection of pipelines is not written yet");
            }
            pipeline::compute_pipeline(f, Obj(0), e)
        }

        - "newComputePipelineStateWithDescriptor:options:reflection:error:" "@@:@Q^@^@"
        fn(me: Id, s: Sel, d: Id, o: usize, r: *mut Id, e: *mut Id) -> Id {
            if !r.is_null() {
                *r = 0;
            }
            let d = &*data_of::<CompDesc>(d);
            pipeline::compute_pipeline(d.function.0, d.label.clone(), e)
        }

        - "newComputePipelineStateWithFunction:completionHandler:" "v@:@@?"
        fn(me: Id, s: Sel, object: Id, b: Id) {
            objc_retain(object);
            let b = _Block_copy(b);
            sync::thread("Metal pipeline", move || {
                pooled(|| {
                    let mut e = 0;
                    let compute_pipeline = pipeline::compute_pipeline(object, Obj(0), &mut e);
                    call_block!(b, (Id, Id) -> (), compute_pipeline, e);
                    objc_release(compute_pipeline);
                    objc_release(b);
                    objc_release(object);
                })
            });
        }
    }

    class MTLCaptureManager: NSObject [()] {
        + "sharedCaptureManager" "@@:"
        fn(me: Id, s: Sel) -> Id {
            static O: AtomicUsize = AtomicUsize::new(0);
            if O.load(Acquire) == 0 {
                let n = create(me);
                if O.compare_exchange(0, n, AcqRel, Acquire).is_err() {
                    objc_release(n);
                }
            }
            O.load(Acquire)
        }

        - "supportsDestination:" "c@:q"
        fn(me: Id, s: Sel, d: usize) -> bool {
            false
        }

        - "newCaptureScopeWithDevice:" "@@:@"
        fn(me: Id, s: Sel, d: Id) -> Id {
            create(class("YXMetalCaptureScope"))
        }

        - "newCaptureScopeWithCommandQueue:" "@@:@"
        fn(me: Id, s: Sel, q: Id) -> Id {
            create(class("YXMetalCaptureScope"))
        }

        - "isCapturing" "c@:"
        fn(me: Id, s: Sel) -> bool {
            false
        }

        - "startCaptureWithDescriptor:error:" "c@:@^@"
        fn(me: Id, s: Sel, d: Id, e: *mut Id) -> bool {
            error(e, "captures are not supported");
            false
        }

        - "stopCapture" "v@:"
        fn(me: Id, s: Sel) {}

        - "defaultCaptureScope" "@@:"
        fn(me: Id, s: Sel) -> Id {
            0
        }

        - "setDefaultCaptureScope:" "v@:@"
        fn(me: Id, s: Sel, o: Id) {}
    }

    class YXMetalCaptureScope: NSObject [Obj] {
        - "device" "@@:"
        fn(me: Id, s: Sel) -> Id {
            object()
        }

        - "commandQueue" "@@:"
        fn(me: Id, s: Sel) -> Id {
            0
        }

        - "beginScope" "v@:"
        fn(me: Id, s: Sel) {}

        - "endScope" "v@:"
        fn(me: Id, s: Sel) {}

        - "label" "@@:"
        fn(me: Id, s: Sel) -> Id {
            (*data_of::<Obj>(me)).0
        }

        - "setLabel:" "v@:@"
        fn(me: Id, s: Sel, v: Id) {
            *data_of::<Obj>(me) = Obj(msg!(v, "copyWithZone:", (usize) -> Id, 0));
        }
    }
}
