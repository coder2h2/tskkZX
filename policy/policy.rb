PROFILE_SAFE         = 0
PROFILE_CODING       = 1
PROFILE_GAMING       = 2
PROFILE_ZETA_EXTREME = 3

def active_profile
  PROFILE_ZETA_EXTREME
end

def msr_max_throughput
  1
end

def coding_ramdisk_gb
  4
end

def gaming_hugepages_gb
  2
end

def gpu_pcie_boost
  1
end
