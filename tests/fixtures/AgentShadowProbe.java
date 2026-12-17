import java.lang.instrument.Instrumentation;
import java.util.jar.JarFile;

public class AgentShadowProbe {
    static Class<?> early;
    static Class<?> literal;
    static ClassLoader system;

    public static void agentmain(String args, Instrumentation inst) throws Exception {
        system = ClassLoader.getSystemClassLoader();
        early = system.loadClass("shadow.Early");
        literal = shadow.Bound.class;
        System.out.println(shadow.Static.origin());
        append(inst);
        System.out.println(shadow.AfterAppend.origin());
    }

    private static void append(Instrumentation inst) throws Exception {
        try (JarFile jar = new JarFile(System.getProperty("extra"))) {
            inst.appendToBootstrapClassLoaderSearch(jar);
        }
    }

    static void show(Class<?> type) throws Exception {
        System.out.println(type.getName() + " " + (type.getClassLoader() == null)
                + " " + type.getMethod("origin").invoke(null));
    }

    private static void checkTypes(Object item, Object other) {
        System.out.println("instance " + (item instanceof shadow.Instance));
        try {
            System.out.println("cast " + (((shadow.Instance) item) == item));
        } catch (ClassCastException ex) {
            System.out.println("cast rejected");
        }
        System.out.println("other " + (other instanceof shadow.Early));
        try {
            System.out.println("other cast " + (((shadow.Early) other) == other));
        } catch (ClassCastException ex) {
            System.out.println("other rejected");
        }
        Object[] values = new shadow.Instance[2];
        System.out.println("component " + (values.getClass().getComponentType() == item.getClass()));
        System.out.println("literal " + (values.getClass() == shadow.Instance[].class));
        System.out.println("array " + (values instanceof shadow.Instance[]));
        try {
            values[0] = item;
            System.out.println("store " + (values[0] == item));
        } catch (ArrayStoreException ex) {
            System.out.println("store rejected");
        }
        Object[] local = new shadow.Early[1];
        try {
            local[0] = other;
            System.out.println("other stored");
        } catch (ArrayStoreException ex) {
            System.out.println("other store rejected");
        }
        Object[][] matrix = new shadow.Instance[1][1];
        System.out.println("matrix " + (matrix[0].getClass() == values.getClass()));
        System.out.println("matrix literal " + (matrix.getClass() == shadow.Instance[][].class));
        Object otherArray = java.lang.reflect.Array.newInstance(other.getClass(), 1);
        System.out.println("other array " + (otherArray instanceof shadow.Early[]));
        try {
            System.out.println("other array cast " + ((shadow.Early[]) otherArray).length);
        } catch (ClassCastException ex) {
            System.out.println("other array rejected");
        }
    }

    public static void main(String[] args) throws Exception {
        show(early);
        System.out.println(shadow.Direct.add(5));
        System.out.println(shadow.Data.value);
        shadow.Data.value = 42;
        System.out.println(Class.forName("shadow.Data", true, null).getField("value").getInt(null));
        int count = 1;
        shadow.Data.update(count++, shadow.Direct.origin(), count++);
        System.out.println(shadow.Data.value + " " + count);
        System.out.println(shadow.Static.add(5));
        shadow.Instance item = new shadow.Instance(3);
        System.out.println(item.number);
        item.number = 7;
        System.out.println(item.read());
        System.out.println(item.getClass() == shadow.Instance.class);
        shadow.Early local = new shadow.Early(3);
        System.out.println(local.number + " " + local.read());
        System.out.println(system.loadClass("shadow.Static").getClassLoader() == system);
        System.out.println(early == system.loadClass("shadow.Early"));
        System.out.println(early == Class.forName("shadow.Early", false, system));
        show(Class.forName("shadow.Early", false, null));
        System.out.println(literal == system.loadClass("shadow.Bound"));
        String name = System.getProperty("late", "shadow.Late");
        Class<?> late = system.loadClass(name);
        show(late);
        System.out.println(late == Class.forName(name, true, null));
        System.out.println(late == Class.forName(name, false, system));
        show(Class.forName("shadow.ByName"));
        show(shadow.Constant.class);
        show(system.loadClass("shadow.OnlyApp"));
        Object other = Class.forName("shadow.Early", true, null)
                .getConstructor(int.class).newInstance(4);
        checkTypes(item, other);
    }
}
