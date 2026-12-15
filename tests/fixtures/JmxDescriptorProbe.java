import java.util.Arrays;
import javax.management.*;

public class JmxDescriptorProbe {
    private static void read(DescriptorRead source) {
        Descriptor descriptor = source.getDescriptor();
        System.out.println(descriptor.getFieldValue("key") + "/" + descriptor.isValid() +
                "/" + (descriptor.clone() == descriptor));
    }

    private static void error(int kind, Descriptor d) {
        try {
            switch (kind) {
                case 0: d.setField("KEY", 3); break;
                case 1: d.removeField("KEY"); break;
                case 2: d.getFieldValue(""); break;
                case 3: d.setFields(new String[0], new Object[1]); break;
                case 4: new ImmutableDescriptor("a=1", "A=2"); break;
                case 5: new ImmutableDescriptor("bad"); break;
                case 6: new ImmutableDescriptor(new String[1], new Object[0]); break;
                case 7: new ImmutableDescriptor("=x"); break;
            }
            System.out.println("unexpected");
        } catch (RuntimeOperationsException ex) {
            System.out.println(ex.getTargetException().getClass().getName() + "/" +
                    ex.getTargetException().getMessage());
        } catch (IllegalArgumentException ex) {
            System.out.println(ex.getMessage());
        }
    }

    private static void manyFields() {
        // Multiplication by an odd number permutes all 256 indices.
        String[] names = new String[256];
        Object[] values = new Object[names.length];
        for (int i = 0; i < names.length; i++) {
            int n = (i * 73) & 255;
            names[i] = "name" + n;
            values[i] = n;
        }
        Descriptor descriptor = new ImmutableDescriptor(names, values);
        String[] sorted = descriptor.getFieldNames();
        Object[] ordered = descriptor.getFieldValues((String[]) null);
        for (int i = 0; i < sorted.length; i++) {
            if (!sorted[i].equals("name" + ordered[i]) ||
                    (i > 0 && sorted[i - 1].compareToIgnoreCase(sorted[i]) >= 0)) {
                throw new AssertionError(i);
            }
        }
        System.out.println(sorted.length + "/" + descriptor.getFieldValue("NAME173"));
    }

    public static void main(String[] args) {
        manyFields();
        Descriptor empty = ImmutableDescriptor.EMPTY_DESCRIPTOR;
        System.out.println(empty.getFieldNames().length + "/" +
                (empty == new MBeanFeatureInfo("x", "y").getDescriptor()));
        String[] keys = {"Z", "key", "aa", "B"};
        Object[] items = {null, 42, "word", "two"};
        Descriptor d = new ImmutableDescriptor(keys, items);
        keys[1] = null;
        items[1] = null;
        d.getFieldNames()[0] = "ignored";
        System.out.println(Arrays.toString(d.getFieldNames()));
        System.out.println(Arrays.toString(d.getFields()));
        System.out.println(Arrays.toString(d.getFieldValues((String[]) null)));
        System.out.println(Arrays.toString(d.getFieldValues("KEY", null, "", "missing", "b")));
        d.setFields(new String[]{"key", "Z"}, new Object[]{42, null});
        d.removeField("missing");
        d.removeField(null);
        for (int i = 0; i < 8; i++) error(i, d);
        ImmutableDescriptor text = new ImmutableDescriptor("x=a=b", "key=", "z=end");
        System.out.println(Arrays.toString(text.getFields()) + "/" + (text.clone() == text));
        Descriptor arrays = new ImmutableDescriptor(new String[]{"value"}, new Object[]{new int[]{5}});
        ((int[]) arrays.getFieldValue("VALUE"))[0] = 3;
        System.out.println(((int[]) arrays.getFieldValue("value"))[0]);
        java.util.Map<String, Object> map = new java.util.LinkedHashMap<>();
        map.put("Z", 7);
        map.put("a", "text");
        ImmutableDescriptor snapshot = new ImmutableDescriptor(map);
        map.clear();
        map.put("x", null);
        map.put("X", "duplicate");
        try {
            new ImmutableDescriptor(map);
        } catch (IllegalArgumentException e) {
            System.out.println(e.getMessage());
        }
        ImmutableDescriptor replaced = new ImmutableDescriptor(
                new String[]{"Z", "x", "B", "X", "b", "A"},
                new Object[]{7, null, null, "new", "two", 3});
        System.out.println(Arrays.toString(replaced.getFields()));
        System.out.println(Arrays.toString(snapshot.getFields()));
        read(new MBeanFeatureInfo("x", "desc", d));
        MBeanParameterInfo p = new MBeanParameterInfo("p", "int", "arg", d);
        read(p);
        MBeanParameterInfo[] params = {p};
        MBeanConstructorInfo ctor = new MBeanConstructorInfo("C", "ctor", params, d);
        MBeanAttributeInfo attr = new MBeanAttributeInfo("a", "boolean", "attr", true, true, true, d);
        MBeanOperationInfo op = new MBeanOperationInfo("op", "call", params, "void", 1, d);
        MBeanNotificationInfo event = new MBeanNotificationInfo(new String[]{"alert"}, "evt", "event", d);
        read(ctor);
        read(attr);
        read(op);
        read(event);
        read(new MBeanInfo("C", "desc", new MBeanAttributeInfo[]{attr},
                new MBeanConstructorInfo[]{ctor}, new MBeanOperationInfo[]{op},
                new MBeanNotificationInfo[]{event}, d));
        System.out.println(ctor.getSignature()[0].getType() + "/" + attr.getType() + "/" +
                op.getReturnType() + "/" + event.getNotifTypes()[0]);
    }
}
