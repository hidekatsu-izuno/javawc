public class BootPackageProbe {
    public static void main(String[] args) throws Exception {
        Package first = null;
        for (String name : args) {
            try {
                Class<?> type = Class.forName("sample." + name);
                Package pkg = type.getPackage();
                if (first == null) first = pkg;
                System.out.println(name + " " + (pkg == first) + " " + pkg
                    + " " + pkg.getImplementationVersion() + " " + pkg.getImplementationVendor()
                    + " " + pkg.isSealed() + " "
                    + pkg.isSealed(type.getProtectionDomain().getCodeSource().getLocation()));
            } catch (SecurityException violation) {
                System.out.println(name + " " + violation.getMessage());
            }
        }
    }
}
