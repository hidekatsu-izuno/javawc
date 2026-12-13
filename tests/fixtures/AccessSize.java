public class AccessSize {
    public static void main(String[] args) {
        Module base = Object.class.getModule();
        Module app = AccessSize.class.getModule();
        for (String pkg : args) {
            System.out.println(base.isOpen(pkg, app) + " " + base.isExported(pkg, app) + " "
                    + base.canRead(app) + " " + base.isOpen(pkg) + " " + base.isExported(pkg));
        }
    }
}
