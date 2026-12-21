# Missing dependencies

First determine whether the failure occurs while building or while loading an installed extension.

For a source build, run `jd doctor` and follow the matching platform prerequisites. On Linux, install the system packages listed in [Linux prerequisites](../install/INSTALL_LINUX_PREREQ.md). On Windows, confirm the MSVC C++ build tools are installed. On macOS, confirm the Xcode command-line tools are available.

For an editor launch or extension-load failure, check that the Jackdaw build, target architecture and extension ABI match. Read the editor log for the first missing library or load error, then consult the platform guide. A bundle built for another target cannot be fixed by installing a compiler after the fact; obtain or build a bundle for the editor's target.
