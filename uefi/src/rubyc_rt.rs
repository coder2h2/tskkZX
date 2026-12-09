#[cfg(target_arch = "x86_64")]
mod x86_impl {
    use core::arch::global_asm;
    use core::ffi::c_char;

    global_asm!(include_str!("../../policy/policy_kernel.s"));

    #[inline]
    pub fn decode_fixnum(tagged: usize) -> usize {
        tagged >> 1
    }

    static mut CONST_NAMES: [&[u8]; 16] = [b""; 16];
    static mut CONST_VALS: [usize; 16] = [0; 16];
    static mut CONST_COUNT: usize = 0;

    unsafe fn cstr_bytes<'a>(ptr: *const c_char) -> &'a [u8] {
        let mut len = 0;
        while *ptr.add(len) != 0 {
            len += 1;
        }
        core::slice::from_raw_parts(ptr as *const u8, len)
    }

    #[no_mangle]
    pub extern "sysv64" fn rb_init() {}

    #[no_mangle]
    pub extern "sysv64" fn rb_shutdown() {}

    #[no_mangle]
    pub extern "sysv64" fn rb_top_self() -> usize {
        static TOP_OBJ: u64 = 0;
        &TOP_OBJ as *const u64 as usize
    }

    #[no_mangle]
    pub extern "sysv64" fn rb_object_class() -> usize {
        1
    }

    #[no_mangle]
    pub unsafe extern "sysv64" fn rb_const_set(_klass: usize, name: *const c_char, val: usize) -> usize {
        let bytes = cstr_bytes(name);
        for i in 0..CONST_COUNT {
            if CONST_NAMES[i] == bytes {
                CONST_VALS[i] = val;
                return val;
            }
        }
        if CONST_COUNT < 16 {
            CONST_NAMES[CONST_COUNT] = bytes;
            CONST_VALS[CONST_COUNT] = val;
            CONST_COUNT += 1;
        }
        val
    }

    #[no_mangle]
    pub unsafe extern "sysv64" fn rb_const_get(_klass: usize, name: *const c_char) -> usize {
        let bytes = cstr_bytes(name);
        for i in 0..CONST_COUNT {
            if CONST_NAMES[i] == bytes {
                return CONST_VALS[i];
            }
        }
        1
    }

    #[no_mangle]
    pub extern "sysv64" fn rb_def_method(_klass: usize, _name: *const c_char, _fn_ptr: usize, _argc: usize) {}

    #[no_mangle]
    pub extern "sysv64" fn rb_sym_intern(_name: *const c_char) -> usize {
        0
    }

    extern "sysv64" {
        pub fn _rb_main_body(argc: usize, self_obj: usize, block: usize, kw: usize, flags: usize) -> usize;
        pub fn _rb_fn_m_active_profile_0(argc: usize, self_obj: usize, block: usize, kw: usize, flags: usize) -> usize;
        pub fn _rb_fn_m_msr_max_throughput_1(argc: usize, self_obj: usize, block: usize, kw: usize, flags: usize) -> usize;
        pub fn _rb_fn_m_coding_ramdisk_gb_2(argc: usize, self_obj: usize, block: usize, kw: usize, flags: usize) -> usize;
        pub fn _rb_fn_m_gaming_hugepages_gb_3(argc: usize, self_obj: usize, block: usize, kw: usize, flags: usize) -> usize;
        pub fn _rb_fn_m_gpu_pcie_boost_4(argc: usize, self_obj: usize, block: usize, kw: usize, flags: usize) -> usize;
    }

    pub unsafe fn eval() -> (usize, usize, usize, usize, usize) {
        let top = rb_top_self();
        _rb_main_body(0, top, 0, 0, 4);
        let profile = decode_fixnum(_rb_fn_m_active_profile_0(0, top, 0, 0, 0));
        let msr = decode_fixnum(_rb_fn_m_msr_max_throughput_1(0, top, 0, 0, 0));
        let ramdisk = decode_fixnum(_rb_fn_m_coding_ramdisk_gb_2(0, top, 0, 0, 0));
        let hugepages = decode_fixnum(_rb_fn_m_gaming_hugepages_gb_3(0, top, 0, 0, 0));
        let gpu_boost = decode_fixnum(_rb_fn_m_gpu_pcie_boost_4(0, top, 0, 0, 0));
        (profile, msr, ramdisk, hugepages, gpu_boost)
    }
}

pub unsafe fn eval_rubyc_policy() -> (usize, usize, usize, usize, usize) {
    #[cfg(target_arch = "x86_64")]
    {
        x86_impl::eval()
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        (2, 0, 4, 2, 0)
    }
}
