import java.net.URL;

public class BootWrapperProbe {
    static {
        System.out.println("main initialized with " + Thread.currentThread().getContextClassLoader().getClass().getName());
    }

    public static void main(String[] args) throws Exception {
        ClassLoader wrapper = Thread.currentThread().getContextClassLoader();
        System.out.println(wrapper.getParent() == BootWrapperProbe.class.getClassLoader());
        System.out.println(wrapper != ClassLoader.getSystemClassLoader());
        System.out.println(wrapper.getResourceAsStream("wrapper.bin").read());
        System.out.println(args[0]);
    }
}

abstract class Wrapper extends ClassLoader {
    Wrapper(ClassLoader parent) {
        super(parent);
        System.out.println("outer context " + (Thread.currentThread().getContextClassLoader() == ClassLoader.getSystemClassLoader()));
        System.out.println("parent " + (parent == Wrapper.class.getClassLoader()));
    }

    @Override public Class<?> loadClass(String name) throws ClassNotFoundException {
        if (name.equals("BootWrapperProbe")) {
            System.out.println("lookup through context " + (Thread.currentThread().getContextClassLoader() == this));
        }
        return super.loadClass(name);
    }
}

class ParentWrapper extends Wrapper {
    private ParentWrapper(ClassLoader parent) { super(parent); }
    ParentWrapper(URL[] urls, ClassLoader parent) { super(parent); throw new AssertionError(); }
    ParentWrapper() { super(null); throw new AssertionError(); }
}

class UrlWrapper extends Wrapper {
    UrlWrapper(URL[] urls, ClassLoader parent) {
        super(parent);
        System.out.println("urls " + urls.length);
    }
    UrlWrapper() { super(null); throw new AssertionError(); }
}

class EmptyWrapper extends Wrapper {
    EmptyWrapper() { super(EmptyWrapper.class.getClassLoader()); }
}
