import java.io.Serializable;

public class ClassForNameProbe {
    static class Initialized {
        static {
            System.out.println("initialized");
        }
    }

    static class Aa {}
    static class BB {}

    static class Broken {
        static {
            fail();
        }

        private static void fail() {
            throw new IllegalStateException("broken initializer");
        }
    }

    static class ObservingLoader extends ClassLoader {
        ObservingLoader(ClassLoader parent) {
            super(parent);
        }

        @Override
        public Class<?> loadClass(String name) throws ClassNotFoundException {
            if (name.startsWith("ClassForNameProbe")) {
                System.out.println("load " + name);
            }
            return super.loadClass(name);
        }
    }

    public static void main(String[] args) throws Exception {
        ClassLoader app = ClassForNameProbe.class.getClassLoader();
        String name = "ClassForNameProbe$Initialized";
        Class<?> type = Class.forName(name, false, app);
        System.out.println(type == Initialized.class);

        Class<?> array = Class.forName("[L" + name + ";", true, new ObservingLoader(app));
        System.out.println(array.isArray());
        System.out.println(array.getComponentType() == type);
        System.out.println(array.getClassLoader() == app);
        System.out.println(array == Initialized[].class);
        Class<?> dynamic = Class.forName("[[[L" + name + ";", false, app);
        System.out.println(dynamic.getName());
        System.out.println(dynamic.getSuperclass() == Object.class);
        System.out.println(dynamic == Class.forName(dynamic.getName()));
        System.out.println(dynamic.getComponentType().getComponentType() == array);
        System.out.println(Object[].class.isAssignableFrom(dynamic));
        System.out.println(Cloneable.class.isAssignableFrom(dynamic));
        System.out.println(Serializable.class.isAssignableFrom(dynamic));
        System.out.println(dynamic.isAssignableFrom(array));
        System.out.println(dynamic.isAssignableFrom(Class.forName("[[[Ljava.lang.Object;")));
        System.out.println(Object[].class.isAssignableFrom(Class.forName("[[I")));
        System.out.println(Class.forName("[I").getComponentType() == int.class);
        System.out.println(Class.forName("[I").isInstance(new int[1]));
        System.out.println(Class.forName("[J").isInstance(new int[1]));
        Class<?> primitive = Class.forName("[C", false, null);
        System.out.println(primitive.getComponentType() == char.class);
        System.out.println(primitive.getClassLoader() == null);

        StringBuilder descriptor = new StringBuilder();
        for (int rank = 0; rank < 255; rank++) {
            descriptor.append('[');
        }
        descriptor.append('I');
        System.out.println(Class.forName(descriptor.toString()).getName().equals(descriptor.toString()));
        expectMissing("[" + descriptor.toString(), app);

        System.out.println(Class.forName(name) == type);
        System.out.println(Class.forName(name) == type);
        System.out.println(Class.forName("java.lang.String", false, null) == String.class);
        expectMissing(name, null);
        expectMissing("does.not.Exist", app);
        try {
            Class.forName("missing.literal.Class");
        } catch (ClassNotFoundException expected) {
            System.out.println(expected.getMessage() + "|" + (expected.getCause() == null));
        }
        System.out.println(Class.forName("ClassForNameProbe$Aa") == Aa.class);
        System.out.println(Class.forName("ClassForNameProbe$BB") == BB.class);
        expectMissing("java/lang/String", app);
        expectMissing("[Ljava/lang/String;", app);
        expectMissing("[V", app);
        try {
            app.loadClass("[I");
        } catch (ClassNotFoundException expected) {
            System.out.println("loadClass rejected array name");
        }
        try {
            Class.forName(null);
        } catch (NullPointerException expected) {
            System.out.println("null name rejected");
        }

        String broken = "ClassForNameProbe$Broken";
        System.out.println(Class.forName(broken, false, app).getName());
        try {
            Class.forName(broken);
        } catch (ExceptionInInitializerError expected) {
            System.out.println(expected.getCause().getMessage());
        }
        try {
            Class.forName(broken, true, app);
        } catch (NoClassDefFoundError expected) {
            System.out.println("initialization failure remembered");
        }
    }

    private static void expectMissing(String name, ClassLoader loader) throws Exception {
        try {
            Class.forName(name, false, loader);
            System.out.println("unexpected class " + name);
        } catch (ClassNotFoundException expected) {
            System.out.println("class missing");
        }
    }
}
