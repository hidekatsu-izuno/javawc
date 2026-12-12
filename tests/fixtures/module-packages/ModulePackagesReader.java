package modulepackages;

import java.util.Set;

final class ModulePackagesReader {
    static boolean namedPackages(Module module, String first, String second) {
        Set<String> fromDescriptor = module.getDescriptor().packages();
        return fromDescriptor.contains(first) && fromDescriptor.contains(second)
                && fromDescriptor == module.getPackages();
    }
}
