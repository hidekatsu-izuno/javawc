public class BootPackageProbe {
    public static void main(String[] args) throws Exception {
        Package first = null;
        for (String name : args) {
            String binaryName = "sample." + name;
            ClassLoader loader = BootPackageProbe.class.getClassLoader();
            try {
                Class<?> loaded = Class.forName(binaryName, false, loader);
                System.out.println("loaded " + name + " " + (loaded == loader.loadClass(binaryName)));
            } catch (SecurityException violation) {
                System.out.println("load rejected " + name + " " + violation.getMessage());
            }
            try {
                Class<?> type = Class.forName(binaryName);
                if (type != Class.forName(binaryName)) throw new AssertionError(name);
                Package pkg = type.getPackage();
                if (first == null) first = pkg;
                System.out.println(name + " " + (pkg == first) + " " + pkg
                    + " " + pkg.getImplementationVersion() + " " + pkg.getImplementationVendor()
                    + " " + pkg.isSealed() + " "
                    + pkg.isSealed(type.getProtectionDomain().getCodeSource().getLocation()));
            } catch (SecurityException violation) {
                System.out.println(name + " " + violation.getMessage());
                try {
                    Class.forName(binaryName);
                    throw new AssertionError("retry succeeded " + name);
                } catch (SecurityException retry) {
                    System.out.println("retry " + name + " " + retry.getMessage());
                }
            }
        }
    }
}
