package launch;

import java.util.concurrent.atomic.AtomicInteger;

public class ManifestAccessProbe {
    public static void main(String[] args) throws Exception {
        Module app = ManifestAccessProbe.class.getModule();
        Module base = Object.class.getModule();
        Module unnamed = ClassLoader.getSystemClassLoader().getUnnamedModule();
        for (String pkg : new String[]{"jdk.internal.misc", "jdk.internal.vm", "jdk.internal.math",
                "java.util.concurrent.atomic", "java.io", "java.nio", "missing"}) {
            System.out.println(pkg + " " + base.isExported(pkg, app) + " " + base.isOpen(pkg, app)
                    + " " + base.isExported(pkg) + " " + base.isOpen(pkg)
                    + " " + base.isExported(pkg, unnamed) + " " + base.isOpen(pkg, unnamed));
        }
        var field = AtomicInteger.class.getDeclaredField("value");
        AtomicInteger counter = new AtomicInteger(5);
        if (field.trySetAccessible()) {
            field.setInt(counter, 42);
        }
        System.out.println(counter.get());
    }
}
