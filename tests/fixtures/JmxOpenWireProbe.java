import java.io.*;
import java.util.Base64;
import java.util.Collections;
import java.util.LinkedList;
import java.util.List;
import java.util.RandomAccess;
import javax.management.*;
import javax.management.openmbean.*;

public class JmxOpenWireProbe {
    // MBeanFeatureInfo writes a non-platform descriptor as a complete object.
    private static final class Unit implements Descriptor {
        private static final long serialVersionUID = 1L;
        private final String unit;
        Unit(String unit) { this.unit = unit; }
        public String[] getFieldNames() { return new String[]{"unit"}; }
        public String[] getFields() { return new String[]{"unit=" + unit}; }
        public Object getFieldValue(String key) { return "unit".equalsIgnoreCase(key) ? unit : null; }
        public Object[] getFieldValues(String... keys) {
            if (keys == null) return new Object[]{unit};
            Object[] values = new Object[keys.length];
            for (int i = 0; i < keys.length; i++) values[i] = getFieldValue(keys[i]);
            return values;
        }
        public void setField(String key, Object value) { throw new UnsupportedOperationException(); }
        public void setFields(String[] keys, Object[] values) { throw new UnsupportedOperationException(); }
        public void removeField(String key) { throw new UnsupportedOperationException(); }
        public boolean isValid() { return true; }
        public Object clone() { return this; }
    }

    private static void writeInfo(ObjectOutputStream out) throws Exception {
        OpenMBeanParameterInfoSupport size = new OpenMBeanParameterInfoSupport(
                "size", "length", SimpleType.INTEGER, 3, 1, 5);
        OpenMBeanParameterInfo[] signature = {size};
        OpenMBeanConstructorInfoSupport ctor = new OpenMBeanConstructorInfoSupport(
                "Sample", "create", signature);
        OpenMBeanOperationInfoSupport op = new OpenMBeanOperationInfoSupport(
                "resize", "resize sample", signature, SimpleType.VOID, MBeanOperationInfo.ACTION);
        OpenMBeanAttributeInfoSupport mode = new OpenMBeanAttributeInfoSupport(
                "mode", "mode", SimpleType.STRING, true, false, false, "A", new String[]{"A", "B"});
        MBeanNotificationInfo note = new MBeanNotificationInfo(
                new String[]{"changed"}, "Change", "change event");
        out.writeObject(new OpenMBeanInfoSupport("Sample", "sample",
                new OpenMBeanAttributeInfo[]{mode}, new OpenMBeanConstructorInfo[]{ctor},
                new OpenMBeanOperationInfo[]{op}, new MBeanNotificationInfo[]{note},
                new ImmutableDescriptor("unit=mm")));
        out.writeObject(size);
        out.writeObject(new MBeanFeatureInfo("width", "width", new Unit("cm")));
    }

    private static void readInfo(ObjectInputStream in) throws Exception {
        OpenMBeanInfoSupport bean = (OpenMBeanInfoSupport) in.readObject();
        OpenMBeanParameterInfoSupport size = (OpenMBeanParameterInfoSupport) in.readObject();
        Descriptor unit = ((MBeanFeatureInfo) in.readObject()).getDescriptor();
        System.out.println((unit instanceof Unit) + "/" + unit.getFieldValue("unit"));
        OpenMBeanAttributeInfoSupport mode = (OpenMBeanAttributeInfoSupport) bean.getAttributes()[0];
        OpenMBeanOperationInfoSupport op = (OpenMBeanOperationInfoSupport) bean.getOperations()[0];
        System.out.println(bean.getClassName() + "/" + bean.getDescription() + "/"
                + bean.getDescriptor().getFieldValue("UNIT") + "/" + bean.getNotifications()[0].getNotifTypes()[0]);
        System.out.println(mode.getType() + "/" + mode.isReadable() + "/" + mode.isWritable() + "/"
                + mode.isIs() + "/" + mode.getDefaultValue() + "/" + mode.isValue("B") + "/" + mode.isValue("C"));
        System.out.println(size.getName() + "/" + size.getDescription() + "/" + size.getType() + "/"
                + size.getDefaultValue() + "/" + size.getMinValue() + "/" + size.getMaxValue() + "/"
                + (size.getDescriptor().getFieldValue("openType") == SimpleType.INTEGER));
        System.out.println(op.getName() + "/" + op.getReturnType() + "/" + op.getImpact() + "/"
                + (op.getReturnOpenType() == SimpleType.VOID) + "/" + (op.getSignature()[0] == size)
                + "/" + (bean.getConstructors()[0].getSignature()[0] == size));
    }

    private static byte[] write() throws Exception {
        String[] keys = {"id", "label"};
        CompositeType row = new CompositeType("Row", "demo", keys, keys,
                new OpenType<?>[]{SimpleType.INTEGER, SimpleType.STRING});
        CompositeDataSupport item = new CompositeDataSupport(row, keys, new Object[]{7, "東京"});
        TabularType type = new TabularType("Table", "rows", row, new String[]{"id"});
        TabularDataSupport table = new TabularDataSupport(type);
        table.put(item);
        ArrayType<?> ints = ArrayType.getPrimitiveArrayType(int[][].class);
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ObjectOutputStream out = new ObjectOutputStream(bytes)) {
            out.writeObject(SimpleType.INTEGER);
            out.writeObject(row);
            out.writeObject(item);
            out.writeObject(type);
            out.writeObject(table);
            out.writeObject(ints);
            out.writeObject(ints);
            out.writeObject(new ArrayType<>(1, SimpleType.STRING));
            out.writeObject(type.getIndexNames());
            out.writeObject(Collections.unmodifiableList(new LinkedList<>(type.getIndexNames())));
            OpenDataException failure = new OpenDataException("表");
            InvalidKeyException key = new InvalidKeyException("id");
            failure.initCause(key);
            failure.addSuppressed(new InvalidOpenTypeException("type"));
            failure.addSuppressed(new KeyAlreadyExistsException());
            out.writeObject(failure);
            out.writeObject(key);
            writeInfo(out);
        }
        if (!"[[I".equals(ints.getClassName())) throw new AssertionError();
        return bytes.toByteArray();
    }

    public static void main(String[] args) throws Exception {
        if (args.length == 2 && args[0].equals("legacy")) {
            byte[] data = Base64.getDecoder().decode(args[1]);
            try (ObjectInputStream in = new ObjectInputStream(new ByteArrayInputStream(data))) {
                OpenMBeanAttributeInfoSupport mode = (OpenMBeanAttributeInfoSupport) in.readObject();
                OpenMBeanOperationInfoSupport op = (OpenMBeanOperationInfoSupport) in.readObject();
                OpenMBeanParameterInfoSupport size = (OpenMBeanParameterInfoSupport) in.readObject();
                Descriptor attr = mode.getDescriptor();
                Descriptor param = size.getDescriptor();
                System.out.println((mode == in.readObject()) + "/" + mode.isWritable() + "/"
                        + (attr.getFieldValue("openType") == SimpleType.STRING) + "/"
                        + attr.getFieldValue("defaultValue") + "/"
                        + mode.getLegalValues().equals(attr.getFieldValue("legalValues")));
                System.out.println((size == op.getSignature()[0]) + "/" + param.getFieldValue("minValue")
                        + "/" + param.getFieldValue("maxValue") + "/" + param.getFieldValue("defaultValue")
                        + "/" + (param.getFieldValue("openType") == SimpleType.INTEGER));
                System.out.println(op.getName() + "/" + op.getImpact() + "/"
                        + (op.getDescriptor().getFieldValue("openType") == SimpleType.VOID));
            }
            return;
        }
        if (args.length > 0 && args[0].equals("write")) {
            System.out.println(Base64.getEncoder().encodeToString(write()));
            return;
        }
        byte[] bytes = args.length == 0 ? write() : Base64.getDecoder().decode(args[0]);
        try (ObjectInputStream in = new ObjectInputStream(new ByteArrayInputStream(bytes))) {
            System.out.println(in.readObject() == SimpleType.INTEGER);
            CompositeType row = (CompositeType) in.readObject();
            CompositeData item = (CompositeData) in.readObject();
            TabularType type = (TabularType) in.readObject();
            TabularData table = (TabularData) in.readObject();
            System.out.println(row.keySet() + "/" + row.getDescription("id") + "/"
                    + (row.getType("id") == SimpleType.INTEGER) + "/" + row.isValue(item));
            System.out.println(item.get("label") + "/" + (item.getCompositeType() == row));
            System.out.println(type.getIndexNames() + "/" + (type.getRowType() == row)
                    + "/" + (table.getTabularType() == type) + "/" + table.size());
            System.out.println(table.get(table.calculateIndex(item)) == item);
            System.out.println(table.remove(new Object[]{7}) == item);
            table.put(item);
            System.out.println(table.get(new Object[]{7}) == item);
            ArrayType<?> ints = (ArrayType<?>) in.readObject();
            System.out.println((ints == in.readObject()) + "/" + ints.getClassName() + "/"
                    + ints.getTypeName() + "/" + ints.getDescription() + "/" + ints.getDimension()
                    + "/" + ints.isPrimitiveArray() + "/" + ints.isArray() + "/" + ints.isValue(new int[0][]));
            ArrayType<?> strings = (ArrayType<?>) in.readObject();
            System.out.println(strings.getClassName() + "/" + strings.getDescription() + "/"
                    + (strings.getElementOpenType() == SimpleType.STRING) + "/" + strings.isArray());
            List<?> names = (List<?>) in.readObject();
            List<?> linked = (List<?>) in.readObject();
            System.out.println((names == type.getIndexNames()) + "/" + (names instanceof RandomAccess)
                    + "/" + (linked instanceof RandomAccess) + "/" + names.equals(linked));
            try {
                names.clear();
                throw new AssertionError();
            } catch (UnsupportedOperationException expected) {
                System.out.println(names);
            }
            OpenDataException failure = (OpenDataException) in.readObject();
            InvalidKeyException key = (InvalidKeyException) in.readObject();
            System.out.println(failure + "/" + key + "/" + (failure.getCause() == key));
            for (Throwable suppressed : failure.getSuppressed()) {
                System.out.println(suppressed);
            }
            readInfo(in);
        }
    }
}
