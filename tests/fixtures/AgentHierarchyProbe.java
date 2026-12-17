import java.lang.instrument.Instrumentation;
import java.util.jar.JarFile;
import shadow.*;

public class AgentHierarchyProbe {
    public static void agentmain(String args, Instrumentation inst) throws Exception {
        try (JarFile jar = new JarFile(System.getProperty("extra"))) {
            inst.appendToBootstrapClassLoaderSearch(jar);
        }
    }

    static void describe(Object value) {
        Class<?> type = value.getClass();
        System.out.println(type.getName() + " " + (type.getClassLoader() == null));
        System.out.println("parent " + type.getSuperclass().getName());
        System.out.println("interface " + type.getInterfaces()[0].getName());
        System.out.println("bases " + (value instanceof AppBase) + " " + (value instanceof BootBase));
        System.out.println("interfaces " + (value instanceof AppTag) + " " + (value instanceof BootTag));
        System.out.println("assignable " + AppBase.class.isAssignableFrom(type)
                + " " + BootBase.class.isAssignableFrom(type));
        if (value instanceof BootTag) System.out.println(((BootTag) value).tag());
        if (value instanceof BootBase) System.out.println(((BootBase) value).inherited());
    }

    public static void main(String[] args) {
        Variant item = new Variant();
        describe(item);
        System.out.println(item.inherited());
        System.out.println(item.number);
        try {
            System.out.println(item.removed());
        } catch (NoSuchMethodError ex) {
            System.out.println("method missing");
        }
        try {
            System.out.println(item.removedField);
        } catch (NoSuchFieldError ex) {
            System.out.println("field missing");
        }
        AppTag tag = item;
        try {
            System.out.println(tag.tag());
        } catch (IncompatibleClassChangeError ex) {
            System.out.println("interface removed");
        }
        Object[] items = new Variant[] { item };
        System.out.println("array bases " + (items instanceof AppBase[]) + " "
                + (items instanceof BootBase[]));
        System.out.println("array interfaces " + (items instanceof AppTag[]) + " "
                + (items instanceof BootTag[]));
        Object[] dest = new AppTag[1];
        try {
            dest[0] = item;
            System.out.println("unexpected store");
        } catch (ArrayStoreException ex) {
            System.out.println("interface store rejected");
        }
        LocalChild child = new LocalChild();
        System.out.println("child loader " + (child.getClass().getClassLoader() == ClassLoader.getSystemClassLoader()));
        System.out.println("child parent " + (child.getClass().getSuperclass() == item.getClass()));
        System.out.println("child assignable " + item.getClass().isInstance(child));
        System.out.println("super " + child.callSuper());
        Grandchild grandchild = new Grandchild();
        System.out.println("grandchild " + (grandchild.getClass().getSuperclass() == child.getClass()));
        System.out.println("ancestor " + grandchild.inherited());
        System.out.println("repeated " + (new LocalChild().getClass() == child.getClass()));
        LocalImpl impl = new LocalImpl();
        System.out.println("implemented " + (impl.getClass().getInterfaces()[0] == BootTag.class));
        System.out.println("default " + impl.tag());
        System.out.println("interface " + ((BootTag) impl).tag());
        LateImpl late = new LateImpl();
        System.out.println("late interface " + (late.getClass().getInterfaces()[0] == LateTag.class));
        System.out.println("late default " + late.late());
    }
}
