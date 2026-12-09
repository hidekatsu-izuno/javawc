import java.lang.module.Configuration;
import java.lang.module.ResolvedModule;
import java.net.http.HttpClient;
import java.util.Objects;
import javax.lang.model.SourceVersion;
import javax.tools.ToolProvider;
import javax.xml.parsers.DocumentBuilderFactory;

public class ModuleIdentityProbe {
    public static void main(String[] args) throws Exception {
        ClassLoader system = ClassLoader.getSystemClassLoader();
        ClassLoader platform = ClassLoader.getPlatformClassLoader();
        Module app = ModuleIdentityProbe.class.getModule();
        Module base = Object.class.getModule();
        Module compiler = ToolProvider.class.getModule();
        Module http = HttpClient.class.getModule();
        Module xml = DocumentBuilderFactory.class.getModule();

        System.out.println(app == system.getUnnamedModule());
        System.out.println(app == ModuleIdentityProbe[][].class.getModule());
        System.out.println(app.getClassLoader() == system);
        System.out.println(app.getName());
        System.out.println(app.isNamed());
        System.out.println(platform.getUnnamedModule() != app);
        System.out.println(base.getName());
        System.out.println(base.isNamed());
        System.out.println(base == int.class.getModule());
        System.out.println(base == int[][].class.getModule());
        System.out.println(base == void.class.getModule());
        System.out.println(base == String[].class.getModule());
        System.out.println(base.getClassLoader() == null);
        System.out.println(String.class.getClassLoader() == null);
        System.out.println(compiler.getName());
        System.out.println(compiler == SourceVersion.class.getModule());
        System.out.println(compiler == ToolProvider[].class.getModule());
        System.out.println(compiler.getClassLoader() == platform);
        System.out.println(ToolProvider.class.getClassLoader() == platform);
        System.out.println(platform.loadClass("javax.tools.ToolProvider") == ToolProvider.class);
        System.out.println(system.loadClass("javax.tools.ToolProvider") == ToolProvider.class);
        System.out.println(http.getName());
        System.out.println(http.getClassLoader() == platform);
        System.out.println(xml.getName());
        System.out.println(xml.getClassLoader() == null);

        Configuration configuration = ModuleLayer.boot().configuration();
        ResolvedModule resolvedBase = configuration.findModule("java.base").get();
        System.out.println(configuration.parents().get(0) == Configuration.empty());
        System.out.println(resolvedBase.configuration() == configuration);
        System.out.println(resolvedBase.reads().isEmpty());
        System.out.println(resolvedBase.reference().descriptor() == base.getDescriptor());
        System.out.println(resolvedBase.reference().location().get());
        System.out.println(compiler.getDescriptor().uses().contains("javax.tools.JavaCompiler"));
        System.out.println(app.getDescriptor() == null);

        ClassLoader one = new ClassLoader() {};
        ClassLoader two = new ClassLoader() {};
        System.out.println(one.getUnnamedModule() == one.getUnnamedModule());
        System.out.println(one.getUnnamedModule() != two.getUnnamedModule());
        System.out.println(one.getUnnamedModule().getClassLoader() == one);
        System.out.println(one.getParent() == system);
        System.out.println(one.getName());
        System.out.println(one.loadClass("ModuleIdentityProbe") == ModuleIdentityProbe.class);
        ClassLoader named = new ClassLoader("example", platform) {};
        System.out.println(named.getName());
        System.out.println(named.getParent() == platform);
        ClassLoader isolated = new ClassLoader(null) {
            @Override
            protected Class<?> findClass(String name) throws ClassNotFoundException {
                if (name.equals("example.Alias")) {
                    return ModuleIdentityProbe.class;
                }
                return super.findClass(name);
            }
        };
        System.out.println(isolated.loadClass("java.lang.String") == String.class);
        System.out.println(isolated.loadClass("example.Alias") == ModuleIdentityProbe.class);
        try {
            isolated.loadClass("javax.tools.ToolProvider");
        } catch (ClassNotFoundException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            new ClassLoader("", null) {};
        } catch (IllegalArgumentException expected) {
            System.out.println("empty loader name");
        }
        System.out.println(Objects.equals(new String("java.compiler"), compiler.getName()));
        System.out.println(Objects.equals(null, app.getName()));
        System.out.println(Objects.equals(null, compiler.getName()));
        try {
            platform.loadClass("ModuleIdentityProbe");
        } catch (ClassNotFoundException expected) {
            System.out.println("application class hidden from platform loader");
        }
    }
}
