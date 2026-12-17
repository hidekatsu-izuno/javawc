public class PackageProfileProbe {
    private static final class Loader extends ClassLoader {
        Package define(String name) {
            return definePackage(name, "Local", "1.8.0", null, null, null, null, null);
        }
    }

    private static void inspect(Package pkg) {
        System.out.println(pkg);
        System.out.println(pkg.getSpecificationTitle());
        System.out.println(pkg.getSpecificationVersion());
        System.out.println(pkg.getSpecificationVendor());
        System.out.println(pkg.getImplementationTitle());
        // Vendor and patch version depend on the runtime distribution.
        System.out.println(pkg.getImplementationVendor() != null);
        System.out.println(pkg.getImplementationVersion() != null);
        for (String version : new String[]{"1.7.9", "1.8", "1.8.0.0", "1.8.1", "1.-1"}) {
            try {
                System.out.println(pkg.isCompatibleWith(version));
            } catch (NumberFormatException e) {
                System.out.println(e.getMessage());
            }
        }
    }

    public static void main(String[] args) {
        inspect(String.class.getPackage());
        inspect(java.util.List.class.getPackage());
        String canonical = "sample.explicit";
        String fresh = new String(canonical.toCharArray());
        Package local = new Loader().define(fresh);
        System.out.println(local.getName() == canonical);
        System.out.println(local.getName() == fresh);
        inspect(local);
    }
}
