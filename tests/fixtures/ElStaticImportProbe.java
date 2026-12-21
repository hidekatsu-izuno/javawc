import jakarta.el.ELException;
import jakarta.el.ImportHandler;

public class ElStaticImportProbe {
    public interface Constants {
        int NUMBER = 17;
        static void utility() {}
    }
    public interface Left extends Constants {}
    public interface Right extends Constants {}
    public static class Parent {
        public static String value;
        public static void action() {}
        private static void secret() {}
        public void instance() {}
    }
    public static class Child extends Parent implements Left, Right {
        static { System.out.println("initialized"); }
        public static void sample(int x) {}
        public static void sample(String x) {}
        public static String own;
        private static String hidden;
        public String local;
    }
    public abstract static class Abstract {
        public static void action() {}
    }

    private static void reject(ImportHandler imports, String name) {
        try {
            imports.importStatic(name);
            throw new AssertionError(name);
        } catch (ELException expected) {
            String shortName = name.substring(name.lastIndexOf('.') + 1);
            System.out.println(name + " rejected " + (imports.resolveStatic(shortName) == null));
        }
    }

    public static void main(String[] args) {
        ImportHandler imports = new ImportHandler();
        if (args.length > 0) {
            imports.importStatic("io.opentelemetry.api.GlobalOpenTelemetry.get");
            Class<?> owner = imports.resolveStatic("get");
            if (owner.getModule() != ElStaticImportProbe.class.getModule()
                    || !owner.getModule().isExported(owner.getPackageName())) {
                throw new AssertionError(owner.getModule());
            }
            System.out.println(owner.getName());
            return;
        }
        String prefix = Child.class.getName() + ".";
        for (String name : new String[]{"own", "sample", "value", "action", "NUMBER"}) {
            imports.importStatic(prefix + name);
            System.out.println(name + " " + (imports.resolveStatic(name) == Child.class));
        }
        for (String name : new String[]{"local", "instance", "secret", "hidden", "utility", "unknown"}) {
            reject(imports, prefix + name);
        }
        reject(imports, "missing.Type.NOPE");
        reject(imports, "io.opentelemetry.api.GlobalOpenTelemetry.get");
        reject(imports, "java.lang.Math.unknown");
        reject(imports, "java.lang.String.length");
        reject(imports, "java.util.List.of");
        reject(imports, "java.lang.Integer.MAX_value");
        reject(imports, "java.lang.Math.");
        reject(imports, "java.lang.Math.PIx");
        reject(imports, Abstract.class.getName() + ".action");
        imports.importStatic("java.lang.Math.max");
        reject(imports, "java.lang.Math.max");
        imports.importStatic("java.lang.Integer.MAX_VALUE");
        System.out.println(imports.resolveStatic("MAX_VALUE") == Integer.class);
        System.out.println(imports.resolveStatic("max") == Math.class);
        System.out.println(imports.resolveStatic("action") == Child.class);
        System.out.println(Child.own);
    }
}
