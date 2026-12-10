import java.io.Externalizable;
import java.io.ObjectInput;
import java.io.ObjectOutput;
import java.io.ObjectStreamClass;
import java.io.ObjectStreamField;
import java.io.Serializable;

public class ObjectStreamMetadataProbe {
    private static int initializations;

    public static class Parent implements Serializable {
        int inherited;
    }

    public static class Default extends Parent implements Marker, WithMethods {
        private static int ignoredStatic = 7;
        public static final int visibleStatic = 5;
        protected transient float visibleTransient;
        private transient Object ignoredTransient;
        boolean aFlag;
        private char é;
        private long zLong;
        java.lang.String another;
        Object object;
        int[] vector;

        public Default() {}
        protected Default(String x) {}
        Default(int[] x) {}
        private Default(long x) {}

        @Override public String run(String[] values) { return values[0]; }
        protected int run(int x) { return x; }
        private void ignored() {}
    }

    public interface Marker extends Serializable {}

    public interface WithMethods extends Serializable {
        String run(String[] values);
    }

    private static final class Narrow implements Serializable {
        private static final short serialVersionUID = -42;
        private byte b;
    }

    static final class Explicit implements Serializable {
        private static final long serialVersionUID = Long.MIN_VALUE + 13;
        short s;
    }

    static final class Late implements Serializable {
        private static final long serialVersionUID = makeUid();
        long makeUid(long value) { return value; }

        private static long makeUid() {
            initializations++;
            return 9223372036854775000L;
        }
    }

    static final class Invalid implements Serializable {
        public static final double serialVersionUID = 123;
    }

    static class InitializedParent implements Serializable {
        static final long serialVersionUID = initialize(2);
    }

    static final class Child extends InitializedParent {}

    static final class InitializedInvalid implements Serializable {
        static final double serialVersionUID = initialize(3);
    }

    private static long initialize(int count) {
        initializations = count;
        return count;
    }

    public static final class External implements Externalizable {
        private int ignored;
        @Override public void readExternal(ObjectInput input) {}
        @Override public void writeExternal(ObjectOutput output) {}
    }

    enum Choice {
        FIRST;

        private static final long serialVersionUID = 100;
    }

    static final class ExposedField extends ObjectStreamField {
        ExposedField(String name, Class<?> type, boolean unshared) {
            super(name, type, unshared);
        }

        void position(int offset) {
            setOffset(offset);
        }
    }

    private static void describe(Class<?> type) {
        ObjectStreamClass descriptor = ObjectStreamClass.lookup(type);
        ObjectStreamClass any = ObjectStreamClass.lookupAny(type);
        System.out.println(any.getName() + "=" + any.getSerialVersionUID() + "/" + any.getFields().length
                + "/" + (any.forClass() == type) + "/" + (descriptor == any) + "/" + (descriptor == null));
    }

    private static void field(ObjectStreamField field) {
        System.out.println(field + "=" + field.getType().getName() + "/" + field.getTypeCode()
                + "/" + field.getTypeString() + "/" + field.getOffset() + "/"
                + field.isPrimitive() + "/" + field.isUnshared());
    }

    public static void main(String[] args) {
        Class<?>[] candidates = { Default.class, Parent.class, Marker.class, WithMethods.class, Narrow.class,
                Explicit.class, Invalid.class, External.class, Choice.class, Object.class, int.class,
                void.class, int[].class, String[][].class, Narrow[].class, Marker[].class };
        for (Class<?> candidate : candidates) {
            describe(candidate);
        }

        System.out.println("initialized=" + initializations);
        ObjectStreamClass late = ObjectStreamClass.lookup(Late.class);
        System.out.println("late=" + initializations + "/" + late.getSerialVersionUID()
                + "/" + initializations + "/" + (late == ObjectStreamClass.lookup(Late.class)));
        ObjectStreamClass.lookup(Child.class);
        System.out.println("parent-initialized=" + initializations);
        ObjectStreamClass.lookup(InitializedInvalid.class);
        System.out.println("invalid-field-initialized=" + initializations);
        ObjectStreamClass descriptor = ObjectStreamClass.lookup(Default.class);
        System.out.println(descriptor);
        for (ObjectStreamField field : descriptor.getFields()) {
            field(field);
        }
        ObjectStreamField[] first = descriptor.getFields();
        ObjectStreamField[] second = descriptor.getFields();
        System.out.println("field-copy=" + (first != second) + "/" + (first[0] == second[0])
                + "/" + (first[0] == descriptor.getField("aFlag")));
        first[0] = null;
        System.out.println("field-find=" + (descriptor.getFields()[0] != null)
                + "/" + (descriptor.getField(null) == null)
                + "/" + (descriptor.getField("AFlag") == null)
                + "/" + (descriptor.getField("inherited") == null));

        ObjectStreamField primitive = new ObjectStreamField("z", double.class);
        ExposedField array = new ExposedField("a", String[].class, true);
        array.position(23);
        field(primitive);
        field(array);
        System.out.println("field-order=" + primitive.compareTo(array) + "/" + array.compareTo(primitive)
                + "/" + primitive.compareTo(new ObjectStreamField("a", int.class))
                + "/" + ("[Ljava/lang/String;" == array.getTypeString())
                + "/" + (array instanceof Comparable));

        try {
            ObjectStreamClass.lookup(null);
        } catch (NullPointerException expected) {
            System.out.println("null-lookup");
        }
        try {
            new ObjectStreamField(null, int.class);
        } catch (NullPointerException expected) {
            System.out.println("null-name");
        }
        try {
            primitive.compareTo("wrong");
        } catch (ClassCastException expected) {
            System.out.println("wrong-compare");
        }
    }
}
