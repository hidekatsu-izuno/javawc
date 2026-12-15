import java.io.ObjectStreamField;
import java.io.Serializable;
import sun.reflect.ReflectionFactory;

public class JdkPersistentFieldsProbe {
    static class Declared implements Serializable {
        private static final ObjectStreamField[] serialPersistentFields = {
            new ObjectStreamField("count", int.class)
        };
    }

    static class Empty implements Serializable {
        private static final ObjectStreamField[] serialPersistentFields = {};
    }

    static class Ignored implements Serializable {
        public static final ObjectStreamField[] serialPersistentFields = {};
    }

    public static void main(String[] args) {
        ReflectionFactory factory = ReflectionFactory.getReflectionFactory();
        ObjectStreamField[] first = factory.serialPersistentFields(Declared.class);
        first[0] = null;
        ObjectStreamField[] second = factory.serialPersistentFields(Declared.class);
        System.out.println("copy " + (first != second) + " " + second[0].getName());
        System.out.println("empty " + (factory.serialPersistentFields(Empty.class) == Empty.serialPersistentFields));
        System.out.println("ignored " + (factory.serialPersistentFields(Ignored.class) == null));
    }
}
