// The same link flags as the iced app: they do not reach dependents, and without the nvcuda.dll
// delay-load an NVENC build would not start on a PC without an NVIDIA driver.
include!("../desktop-native/build.rs");
