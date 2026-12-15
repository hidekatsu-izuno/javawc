import javax.management.Descriptor;
import javax.management.ImmutableDescriptor;

public class JmxDescriptorValueProbe {
    // Field order is deliberately different from the natural descriptor order.
    static final class Custom implements Descriptor {
        public String[] getFieldNames() { return new String[]{"y", "X"}; }
        public String[] getFields() { return new String[]{"y=two", "X=one"}; }
        public Object getFieldValue(String key) { return "X".equalsIgnoreCase(key) ? "one" : "two"; }
        public Object[] getFieldValues(String... keys) {
            Object[] values = new Object[keys.length];
            for (int i = 0; i < keys.length; i++) values[i] = getFieldValue(keys[i]);
            return values;
        }
        public void setField(String key, Object value) { throw new UnsupportedOperationException(); }
        public void setFields(String[] keys, Object[] values) { throw new UnsupportedOperationException(); }
        public void removeField(String key) { throw new UnsupportedOperationException(); }
        public boolean isValid() { return true; }
        public Object clone() { return new Custom(); }
    }

    static void compare(Descriptor left, Object right) {
        System.out.println(left.equals(right) + "/" + left.hashCode() + "/" + left);
    }

    static class Derived extends ImmutableDescriptor {
        Derived(String... fields) { super(fields); }
    }

    static void union() {
        Descriptor empty = ImmutableDescriptor.EMPTY_DESCRIPTOR;
        Descriptor small = new ImmutableDescriptor("x=one");
        Descriptor large = new ImmutableDescriptor("X=one", "Y=two");
        Descriptor other = new ImmutableDescriptor("z=three");
        Descriptor child = new Derived("x=one", "y=two");
        System.out.println(ImmutableDescriptor.union() == empty);
        System.out.println(ImmutableDescriptor.union(null, new ImmutableDescriptor(), null) == empty);
        System.out.println(ImmutableDescriptor.union(null, small, empty) == small);
        System.out.println(ImmutableDescriptor.union(small, large) == large);
        System.out.println(ImmutableDescriptor.union(child) == child);
        System.out.println(ImmutableDescriptor.union(child, small) == child);
        System.out.println(ImmutableDescriptor.union(small, large, other));
        System.out.println(ImmutableDescriptor.union(new Custom(), other));
        Descriptor a = new ImmutableDescriptor(new String[]{"a"}, new Object[]{new int[]{2, 3}});
        Descriptor b = new ImmutableDescriptor(new String[]{"A"}, new Object[]{new int[]{2, 3}});
        System.out.println(ImmutableDescriptor.union(a, b) == a);
        Descriptor nil = new ImmutableDescriptor(new String[]{"x"}, new Object[]{null});
        System.out.println(ImmutableDescriptor.union(nil, small, other));
        try {
            ImmutableDescriptor.union(large, new ImmutableDescriptor("y=bad"));
        } catch (IllegalArgumentException e) {
            System.out.println(e.getMessage());
        }
        try {
            ImmutableDescriptor.union((Descriptor[]) null);
        } catch (NullPointerException e) {
            System.out.println("null input");
        }
    }

    public static void main(String[] args) {
        union();
        ImmutableDescriptor empty = ImmutableDescriptor.EMPTY_DESCRIPTOR;
        compare(empty, new ImmutableDescriptor());
        compare(empty, null);
        compare(empty, "");
        ImmutableDescriptor plain = new ImmutableDescriptor("x=one", "Y=two");
        compare(plain, plain);
        compare(plain, new Custom());
        compare(plain, new ImmutableDescriptor("y=two", "X=one"));
        compare(plain, new ImmutableDescriptor("z=two", "X=one"));
        compare(plain, new ImmutableDescriptor("y=TWO", "X=one"));
        compare(plain, empty);
        int[] data = {3, -5};
        Descriptor mixed = new ImmutableDescriptor(new String[]{"z", "Á", "a", "B"},
                new Object[]{null, 17, data, new Object[]{new long[]{9}, "text", null}});
        Descriptor copy = new ImmutableDescriptor(new String[]{"b", "Z", "á", "A"},
                new Object[]{new Object[]{new long[]{9}, "text", null}, null, 17, new int[]{3, -5}});
        compare(mixed, copy);
        compare(copy, mixed);
        data[0]++;
        compare(mixed, copy);
    }
}
