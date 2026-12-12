package modulepackages;

import java.io.InputStream;
import java.lang.invoke.MethodHandles;
import java.lang.reflect.Proxy;
import java.util.Set;

public final class ModulePackagesProbe {
    private static final class Loader extends ClassLoader {
        void addPackage() {
            definePackage("child.explicit", null, null, null, null, null, null, null);
        }

        Class<?> define(byte[] bytes) {
            return defineClass(null, bytes, 0, bytes.length);
        }
    }

    private static byte[] bytes(String name) throws Exception {
        try (InputStream input = ModulePackagesProbe.class.getResourceAsStream("/" + name)) {
            return input.readAllBytes();
        }
    }

    private static void proxyPackages(ClassLoader loader) {
        Class<?> proxy = Proxy.newProxyInstance(loader, new Class<?>[] {Runnable.class},
                (receiver, method, arguments) -> null).getClass();
        Module module = proxy.getModule();
        String name = proxy.getPackageName();
        boolean before = module.getPackages().contains(name);
        Package defined = proxy.getPackage();
        System.out.println("proxy " + (loader == null) + " " + module.isNamed() + ":"
                + before + ":" + (defined != null && defined.getName().equals(name))
                + ":" + module.getPackages().contains(name));
    }

    public static void main(String[] args) throws Exception {
        Module library = ModuleLayer.boot().findModule("proxy.fixture").orElse(null);
        Module base = Object.class.getModule();
        Module named = library == null ? base : library;
        String first = library == null ? "java.lang" : "proxy.api";
        String second = library == null ? "java.lang.reflect" : "proxy.internal";
        MethodHandles.lookup().defineClass(bytes("module-packages-reader.bin"));
        System.out.println("transferred " + ModulePackagesReader.namedPackages(named, first, second));
        Set<String> namedPackages = named.getPackages();
        System.out.println("named " + namedPackages.contains(first) + ":"
                + namedPackages.contains(second) + ":"
                + (namedPackages == named.getDescriptor().packages()));
        try {
            namedPackages.add("scratch");
            System.out.println("named mutable");
        } catch (UnsupportedOperationException expected) {
            System.out.println("named immutable");
        }

        ClassLoader appLoader = ModulePackagesProbe.class.getClassLoader();
        Module app = appLoader.getUnnamedModule();
        Set<String> snapshot = app.getPackages();
        System.out.println("before " + snapshot.contains("modulepackages") + ":"
                + snapshot.contains("modulepackages.dormant"));
        Class.forName("modulepackages.dormant.Delayed", false, app.getClassLoader());
        snapshot.add("scratch");
        Set<String> current = app.getPackages();
        System.out.println("after " + current.contains("modulepackages.dormant") + ":"
                + current.contains("scratch") + ":" + snapshot.contains("modulepackages.dormant"));
        if (library != null) {
            Class.forName(library, "proxy.api.PublicInterface");
            System.out.println("same-loader named " + app.getPackages().contains("proxy.api"));
        }
        System.out.println("base " + base.getPackages().contains("java.lang") + ":"
                + (base.getPackages() == base.getDescriptor().packages()));

        Loader loader = new Loader();
        Module child = loader.getUnnamedModule();
        Set<String> empty = child.getPackages();
        loader.addPackage();
        Class<?> defined = loader.define(bytes("defined-package.bin"));
        Set<String> packages = child.getPackages();
        System.out.println("child " + empty.isEmpty() + ":" + packages.contains("child.explicit")
                + ":" + packages.contains("childpkg") + ":" + packages.contains("modulepackages")
                + ":" + (defined.getModule() == child) + ":" + app.getPackages().contains("childpkg"));
        proxyPackages(loader);
        proxyPackages(null);
    }
}
