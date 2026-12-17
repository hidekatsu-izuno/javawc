import javax.tools.ToolProvider;

public class ModuleClassLookupProbe {
    static class Deferred {
        static {
            System.out.println("deferred initialized");
        }
    }

    public static void main(String[] args) throws Exception {
        Module app = ModuleClassLookupProbe.class.getModule();
        Module base = Object.class.getModule();
        Module compiler = ToolProvider.class.getModule();
        System.out.println(Class.forName(app, "ModuleClassLookupProbe") == ModuleClassLookupProbe.class);
        System.out.println(Class.forName(base, "java.lang.String") == String.class);
        Class<?> fromModule = Class.forName(compiler, "javax.tools.SimpleJavaFileObject");
        System.out.println(fromModule.getName());
        System.out.println(fromModule.getModule() == compiler);
        Class<?> array = Class.forName("[Ljavax.tools.DiagnosticCollector;", false, compiler.getClassLoader());
        System.out.println(array.getComponentType().getName());
        System.out.println(array.getComponentType().getModule() == compiler);
        System.out.println(Class.forName(base, "javax.tools.SimpleJavaFileObject") == null);
        System.out.println(Class.forName(compiler, "no.SuchClass") == null);
        System.out.println(Class.forName(app, "[Ljava.lang.String;") == null);
        String name = "ModuleClassLookupProbe$Deferred";
        System.out.println(Class.forName(app, name).getName());
        System.out.println(Class.forName(name).getName());
        try {
            Class.forName((Module) null, name);
        } catch (NullPointerException expected) {
            System.out.println("missing module");
        }
        try {
            Class.forName(compiler, null);
        } catch (NullPointerException expected) {
            System.out.println("missing binary name");
        }
    }
}
