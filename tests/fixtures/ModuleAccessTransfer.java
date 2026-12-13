package accessprobe;

import java.lang.invoke.MethodHandles;

public class ModuleAccessTransfer {
    static class Reader {
        static void services(Module module) {
            System.out.println("services " + module.canUse(Runnable.class) + " " + module.canUse(String.class));
        }

        static void check(Module source, String pkg, Module target) {
            System.out.println(pkg + " " + source.canRead(target) + " "
                    + source.isExported(pkg) + " " + source.isExported(pkg, target) + " "
                    + source.isOpen(pkg) + " " + source.isOpen(pkg, target));
        }
    }

    public static void main(String[] args) throws Exception {
        try (var input = ModuleAccessTransfer.class.getResourceAsStream("/reader.bin")) {
            MethodHandles.lookup().defineClass(input.readAllBytes());
        }
        Module base = Object.class.getModule();
        Module app = ModuleAccessTransfer.class.getModule();
        Module unnamed = ClassLoader.getSystemClassLoader().getUnnamedModule();
        Reader.services(app);
        Reader.services(base);
        Reader.services(unnamed);
        Reader.check(base, "java.lang", app);
        Reader.check(base, "jdk.internal.misc", app);
        Reader.check(base, "jdk.internal.misc", unnamed);
        Reader.check(base, "java.util", app);
        Reader.check(base, "java.util", unnamed);
        Reader.check(base, "jdk.internal.misc", base);
        Reader.check(base, "no.such.package", base);
        Reader.check(app, "accessprobe", app);
        Reader.check(app, "accessprobe", base);
        Reader.check(app, "accessprobe.api", base);
        Reader.check(app, "accessprobe.internal", base);
        Reader.check(app, "accessprobe.internal", unnamed);
        Reader.check(app, "no.such.package", app);
    }
}
