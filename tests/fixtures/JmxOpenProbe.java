import java.util.Date;
import javax.management.ImmutableDescriptor;
import javax.management.openmbean.*;

public class JmxOpenProbe {
    static class Sample extends OpenType<Object> {
        Sample(String name) throws OpenDataException {
            super(name, "  sample ", " custom type  ");
        }
        public boolean isValue(Object value) { return false; }
        public boolean equals(Object other) { return this == other; }
        public int hashCode() { return 7; }
        public String toString() { return getTypeName(); }
    }

    static final class OverrideName extends Sample {
        OverrideName() throws OpenDataException { super("java.lang.String"); }
        public String getClassName() { return "java.lang.String"; }
    }
    static final class SubDate extends Date {}

    static void describe(OpenType<?> type) {
        System.out.println(type.getClassName() + "/" + type.getTypeName() + "/" +
                type.getDescription() + "/" + type.isArray() + "/" + type);
    }

    static class Record implements CompositeData, CompositeDataView {
        final CompositeType type;
        Record(CompositeType type) { this.type = type; }
        public CompositeType getCompositeType() { return type; }
        public Object get(String key) { return null; }
        public Object[] getAll(String[] keys) { return new Object[keys.length]; }
        public boolean containsKey(String key) { return type.containsKey(key); }
        public boolean containsValue(Object value) { return false; }
        public java.util.Collection<?> values() { return java.util.Collections.emptyList(); }
        public CompositeData toCompositeData(CompositeType ignored) { return this; }
    }

    static void composites() throws Exception {
        String[] names = {" z ", "a"};
        String[] descriptions = {" last ", "first"};
        OpenType<?>[] types = {SimpleType.INTEGER, SimpleType.STRING};
        CompositeType type = new CompositeType(" row ", " record ", names, descriptions, types);
        describe(type);
        System.out.println(type.keySet() + "/" + type.getDescription("z") + "/" +
                type.getType("a") + "/" + type.containsKey(" z ") + "/" + type.getType(null));
        System.out.println(type.keySet() == type.keySet());
        try { type.keySet().remove("z"); } catch (UnsupportedOperationException e) {
            System.out.println("unmodifiable");
        }
        CompositeType small = new CompositeType("row", "one",
                new String[]{"a"}, new String[]{"x"}, new OpenType<?>[]{SimpleType.STRING});
        CompositeType copy = new CompositeType("row", "other", names,
                new String[]{"x", "y"}, types);
        CompositeDataView view = new Record(type);
        CompositeData data = view.toCompositeData(type);
        System.out.println(small.isValue(data) + "/" + type.isValue(new Record(small)) + "/" +
                type.isValue(null) + "/" + type.equals(copy) + "/" + type.hashCode());
        names[0] = " a ";
        try { new CompositeType("row", "doc", names, descriptions, types); }
        catch (OpenDataException e) { System.out.println(e.getMessage()); }
        descriptions[1] = " ";
        try { new CompositeType("row", "doc", names, descriptions, types); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        System.out.println(type.getDescription("a") + "/" + type.containsKey("z"));
    }

    static void data() throws Exception {
        String[] names = {"z", "a"};
        CompositeType type = new CompositeType("row", "row", names, names,
                new OpenType<?>[]{SimpleType.INTEGER, SimpleType.STRING});
        Object[] items = {7, "alpha"};
        CompositeData first = new CompositeDataSupport(type, names, items);
        java.util.Map<String,Object> map = new java.util.HashMap<>();
        map.put("a", "alpha");
        map.put("z", 7);
        CompositeDataSupport second = new CompositeDataSupport(type, map);
        map.clear();
        names[0] = "changed";
        items[1] = "changed";
        System.out.println(first + "/" + second.values());
        System.out.println(first.equals(second) + "/" + first.hashCode() + "/" +
                (second.getCompositeType() == type) + "/" + type.isValue(second));
        System.out.println(first.get(" a ") + "/" + first.containsKey(" a ") + "/" +
                first.containsValue(7) + "/" + first.containsKey(null) + "/" +
                java.util.Arrays.toString(first.getAll(new String[]{"z", "a", "z"})) +
                "/" + second.getAll(null).length);
        try { second.values().clear(); }
        catch (UnsupportedOperationException expected) { System.out.println("read-only"); }
        for (String key : new String[]{null, " ", " missing "}) {
            try { first.get(key); }
            catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        }
        CompositeData nullable = new CompositeDataSupport(type,
                new String[]{"z", "a"}, new Object[]{null, null});
        System.out.println(nullable.values() + "/" + nullable.containsValue(null) + "/" +
                nullable.equals(first) + "/" + nullable.hashCode());
        for (String[] keys : new String[][]{null, {}, {"a"}, {"a","a"}, {"b","z"}, {"a","z"}}) {
            try { new CompositeDataSupport(type, keys, new Object[]{"value", "wrong"}); }
            catch (OpenDataException | IllegalArgumentException e) {
                System.out.println(e.getClass().getName() + "/" + e.getMessage());
            }
        }
        try { new CompositeDataSupport(type, map); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
    }

    private static CompositeData row(CompositeType type, Integer id, String label)
            throws OpenDataException {
        return new CompositeDataSupport(type, new String[]{"id", "label"},
                new Object[]{id, label});
    }

    static void tables() throws Exception {
        String[] fields = {"id", "label"};
        CompositeType rowType = new CompositeType("row", "row", fields, fields,
                new OpenType<?>[]{SimpleType.INTEGER, SimpleType.STRING});
        String[] indexes = {"label", "id"};
        TabularType type = new TabularType(" table ", " sample ", rowType, indexes);
        indexes[0] = "id";
        describe(type);
        System.out.println(type.getIndexNames() + "/" + (type.getRowType() == rowType) +
                "/" + type.hashCode() + "/" + type.equals(new TabularType("table", "other",
                rowType, new String[]{"label", "id"})));
        try { type.getIndexNames().clear(); }
        catch (UnsupportedOperationException e) { System.out.println("read-only indexes"); }
        for (String[] bad : new String[][]{null, {}, {" ", null}, {"id", "  "}, {" id "}}) {
            try { new TabularType("table", "table", rowType, bad); }
            catch (OpenDataException | IllegalArgumentException e) {
                System.out.println(e.getClass().getName() + "/" + e.getMessage());
            }
        }
        TabularDataSupport storage = new TabularDataSupport(type, 8, 0.75f);
        TabularData table = storage;
        java.util.Map<Object,Object> map = storage;
        CompositeData a = row(rowType, 1, "a");
        CompositeData b = row(rowType, 2, "b");
        CompositeData c = row(rowType, null, "c");
        Object[] key = table.calculateIndex(a);
        table.put(a);
        System.out.println(java.util.Arrays.toString(key) + "/" + (table.get(key) == a) +
                "/" + table.containsKey(key) + "/" + table.containsValue(a) + "/" +
                (table.getTabularType() == type) + "/" + type.isValue(table) + "/" + type.isValue(a));
        key[0] = "changed";
        System.out.println(map.containsKey("a") + "/" + map.containsKey(new Object[]{"a", 1}) +
                "/" + (map.get(new Object[]{"a", 1}) == a) + "/" + table.get(key));
        for (Object[] bad : new Object[][]{null, {}, {"a"}, {"a", "1"}}) {
            try { table.get(bad); }
            catch (NullPointerException | InvalidKeyException e) {
                System.out.println(table.containsKey(bad) + "/" + e.getMessage());
            }
        }
        try { map.get("a"); } catch (ClassCastException e) { System.out.println("not an array"); }
        for (CompositeData[] batch : new CompositeData[][]{{b, c, b}, {b, a}, {b, null}}) {
            try { table.putAll(batch); }
            catch (KeyAlreadyExistsException | NullPointerException e) {
                System.out.println(table.size() + "/" + table.containsValue(b) + "/" + e.getMessage());
            }
        }
        table.putAll(new CompositeData[]{b, c});
        System.out.println(table.keySet() + "/" + (table.get(new Object[]{"c", null}) == c) +
                "/" + map.entrySet().size() + "/" + table.hashCode());
        TabularDataSupport copy = (TabularDataSupport) storage.clone();
        System.out.println(copy.equals(table) + "/" + (copy.hashCode() == table.hashCode()));
        copy.clear();
        System.out.println(copy.isEmpty() + "/" + table.size() + "/" + table.equals(copy));
        System.out.println((map.remove(new Object[]{"b", 2}) == b) + "/" +
                (table.remove(new Object[]{"c", null}) == c) + "/" + table);
        System.out.println((map.put("ignored", b) == b) + "/" + table.keySet());
        java.util.Map<String,Object> batch = new java.util.HashMap<>();
        batch.put("unused", "invalid");
        try { map.putAll(batch); } catch (ClassCastException e) { System.out.println("bad batch"); }
        batch.put("unused", c);
        map.putAll(batch);
        System.out.println(table.values().remove(b) + "/" + table.keySet());
        CompositeType narrow = new CompositeType("row", "row", new String[]{"id"},
                new String[]{"id"}, new OpenType<?>[]{SimpleType.INTEGER});
        TabularType subset = new TabularType("table", "table", narrow, new String[]{"id"});
        // All three arguments use a more specific component type than the API signature.
        CompositeDataSupport record = new CompositeDataSupport(narrow, new String[]{"id"},
                new Integer[]{7});
        TabularDataSupport typed = new TabularDataSupport(subset);
        typed.putAll(new CompositeDataSupport[]{record});
        System.out.println((typed.get(new Integer[]{7}) == record) + "/" +
                (typed.remove(new Integer[]{7}) == record) + "/" + typed.isEmpty());
        TabularType wide = new TabularType("table", "table", rowType, new String[]{"id"});
        TabularDataSupport extra = new TabularDataSupport(wide);
        System.out.println(subset.isValue(extra) + "/" + wide.isValue(new TabularDataSupport(subset))
                + "/" + type.isValue(extra) + "/" + subset.equals(wide));
        try { extra.put(new CompositeDataSupport(narrow, new String[]{"id"}, new Object[]{1})); }
        catch (InvalidOpenTypeException e) { System.out.println(e.getMessage()); }
        TabularType repeated = new TabularType("repeated", "table", rowType, indexes);
        TabularDataSupport twice = new TabularDataSupport(repeated);
        twice.put(a);
        System.out.println(twice.keySet());
    }

    static void arrays() throws Exception {
        for (Class<?> array : new Class<?>[]{boolean[].class, byte[].class, short[].class,
                char[].class, int[].class, long[].class, float[].class, double[].class,
                int[][].class, double[][][].class}) {
            ArrayType<?> type = ArrayType.getPrimitiveArrayType(array);
            describe(type);
            System.out.println(type.getDimension() + "/" + type.getElementOpenType() + "/" +
                    type.isPrimitiveArray() + "/" + type.hashCode() + "/" +
                    type.isValue(new int[0][]) + "/" + type.isValue(new Integer[0][]));
        }
        ArrayType<int[]> ints = new ArrayType<>(SimpleType.INTEGER, true);
        ArrayType<?> matrix = new ArrayType<>(1, ints);
        ArrayType<Integer[]> boxed = ArrayType.getArrayType(SimpleType.INTEGER);
        ArrayType<Integer[][]> boxedMatrix = ArrayType.getArrayType(boxed);
        System.out.println(matrix.equals(ArrayType.getPrimitiveArrayType(int[][].class)) + "/" +
                matrix.equals(boxedMatrix) + "/" + boxedMatrix.isValue(new Integer[0][]) + "/" +
                (boxedMatrix.getElementOpenType() == SimpleType.INTEGER) + "/" +
                boxed.equals(new ArrayType<>(SimpleType.INTEGER, false)));
        for (Class<?> bad : new Class<?>[]{int.class, String[].class, Integer[][].class}) {
            try { ArrayType.getPrimitiveArrayType(bad); }
            catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        }
        try { new ArrayType<>(0, SimpleType.STRING); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        try { new ArrayType<>(SimpleType.STRING, true); }
        catch (OpenDataException e) { System.out.println(e.getMessage()); }
        String[] fields = {"id", "label"};
        OpenType<?>[] types = {SimpleType.INTEGER, SimpleType.STRING};
        CompositeType rowType = new CompositeType("row", "row", fields, fields, types);
        CompositeType other = new CompositeType("other", "row", fields, fields, types);
        CompositeDataSupport good = (CompositeDataSupport) row(rowType, 1, "one");
        CompositeDataSupport bad = (CompositeDataSupport) row(other, 2, "two");
        ArrayType<CompositeData[]> rows = ArrayType.getArrayType(rowType);
        System.out.println(rows.isValue(null) + "/" + rows.isValue(good) + "/" +
                rows.isValue(new Object[]{good}) + "/" + rows.isValue(new CompositeData[]{bad}) +
                "/" + rows.isValue(new CompositeDataSupport[]{good, null}) + "/" +
                rows.isValue(new CompositeDataSupport[]{good, bad}));
        ArrayType<?> nested = new ArrayType<>(1, rows);
        CompositeDataSupport[][] values = {{good}, {}, {null, good}};
        System.out.println(nested.isValue(values));
        values[2][1] = bad;
        System.out.println(nested.isValue(values));
        values[2] = null;
        try { System.out.println(nested.isValue(values)); }
        catch (NullPointerException e) { System.out.println("null subarray"); }
        TabularType table = new TabularType("records", "records", rowType, new String[]{"id"});
        ArrayType<TabularData[]> tables = ArrayType.getArrayType(table);
        System.out.println(tables.isValue(new TabularDataSupport[]{new TabularDataSupport(table)})
                + "/" + tables.isValue(new CompositeDataSupport[]{good}));
        CompositeType holder = new CompositeType("holder", "holder", new String[]{"data"},
                new String[]{"data"}, new OpenType<?>[]{matrix});
        int[][] payload = {{1}, {2, 3}};
        CompositeData first = new CompositeDataSupport(holder, new String[]{"data"},
                new Object[]{payload});
        CompositeData copy = new CompositeDataSupport(holder, new String[]{"data"},
                new Object[]{new int[][]{{1}, {2, 3}}});
        System.out.println(first + "/" + first.equals(copy) + "/" +
                (first.hashCode() == copy.hashCode()));
        payload[1][0] = 7;
        System.out.println(first.equals(copy) + "/" + (first.hashCode() == copy.hashCode()));
    }

    private static void constraints() throws Exception {
        OpenMBeanParameterInfoSupport range = new OpenMBeanParameterInfoSupport(
                "size", "size", SimpleType.INTEGER, 2, 1, 3);
        OpenMBeanParameterInfo param = range;
        System.out.println(param + "/" + param.getName() + "/" + param.getDescription()
                + "/" + param.getOpenType() + "/" + param.getDefaultValue() + "/"
                + param.getMinValue() + "/" + param.getMaxValue() + "/" + param.hasLegalValues());
        for (Object value : new Object[]{null, 0, 1, 2, 3, 4, "2", 2L}) {
            System.out.println(value + "/" + param.isValue(value));
        }
        OpenMBeanParameterInfoSupport same = new OpenMBeanParameterInfoSupport(
                "size", "another description", SimpleType.INTEGER, 2, 1, 3);
        System.out.println(range.equals(same) + "/" + (range.hashCode() == same.hashCode())
                + "/" + range.equals(new OpenMBeanParameterInfoSupport("size", "size",
                        SimpleType.INTEGER, 2)));
        String[] choices = {"a", "b", "a"};
        OpenMBeanAttributeInfoSupport mode = new OpenMBeanAttributeInfoSupport(
                "mode", "mode", SimpleType.STRING, true, true, false, "b", choices);
        choices[0] = "x";
        OpenMBeanAttributeInfo attr = mode;
        System.out.println(attr.getLegalValues().size() + "/" + attr.hasDefaultValue() + "/"
                + attr.hasMinValue() + "/" + attr.hasMaxValue() + "/" + attr.isReadable() + "/"
                + attr.isWritable() + "/" + attr.isIs() + "/" + mode.getType() + "/"
                + attr.isValue("a") + "/" + attr.isValue("x") + "/" + attr.isValue(null));
        try { attr.getLegalValues().clear(); }
        catch (UnsupportedOperationException e) { System.out.println("immutable choices"); }
        System.out.println(mode.equals(new OpenMBeanAttributeInfoSupport("mode", "other",
                SimpleType.STRING, true, true, false, "b", new String[]{"b", "a"})) + "/"
                + mode.equals(new OpenMBeanAttributeInfoSupport("mode", "other",
                SimpleType.STRING, true, false, false, "b", new String[]{"b", "a"})));
        OpenMBeanAttributeInfoSupport flag = new OpenMBeanAttributeInfoSupport(
                "ok", "test", SimpleType.BOOLEAN, true, false, true);
        System.out.println(flag + "/" + flag.isIs() + "/" + flag.isValue(null));
        OpenMBeanOperationInfoSupport op = new OpenMBeanOperationInfoSupport(
                "resize", "resize", new OpenMBeanParameterInfo[]{range}, SimpleType.VOID, 1);
        OpenMBeanInfoSupport bean = new OpenMBeanInfoSupport("Sample", "sample",
                new OpenMBeanAttributeInfo[]{mode, flag}, null, new OpenMBeanOperationInfo[]{op}, null);
        System.out.println((bean.getAttributes()[0] == mode) + "/" +
                (bean.getOperations()[0].getSignature()[0] == range));
        OpenMBeanParameterInfoSupport converted = new OpenMBeanParameterInfoSupport(
                "size", "size", SimpleType.INTEGER,
                new ImmutableDescriptor("defaultValue=2", "minValue=1", "maxValue=3", "units=ms"));
        System.out.println(converted.isValue(3) + "/" + converted.isValue(4) + "/" +
                converted.getDefaultValue().getClass().getName() + "/" +
                converted.getDescriptor().getFieldValue("defaultValue").getClass().getName() + "/" +
                converted.getDescriptor().getFieldValue("units") + "/" + range.equals(converted));
        OpenMBeanParameterInfoSupport instant = new OpenMBeanParameterInfoSupport(
                "when", "when", SimpleType.DATE,
                new ImmutableDescriptor("defaultValue=Thu, 01 Jan 1970 00:00:00 GMT",
                        "minValue=Jan 1 1970 01:00 GMT+1"));
        System.out.println(((Date) instant.getDefaultValue()).getTime() + "/" +
                instant.isValue(new Date(-1)) + "/" + instant.isValue(new Date(0)));
        OpenMBeanAttributeInfoSupport coded = new OpenMBeanAttributeInfoSupport(
                "code", "code", SimpleType.LONG, true, false, false,
                new ImmutableDescriptor(new String[]{"legalValues", "defaultValue"},
                        new Object[]{new String[]{"1", "2"}, "2"}));
        System.out.println(coded.isValue(2L) + "/" + coded.isValue(1) + "/" +
                coded.getLegalValues().contains(1L) + "/" + coded.getDefaultValue());
        try { new OpenMBeanParameterInfoSupport("x", "x", SimpleType.INTEGER, 1, 2, 3); }
        catch (OpenDataException e) { System.out.println(e.getMessage()); }
        try { new OpenMBeanParameterInfoSupport("x", "x", SimpleType.INTEGER, null, 4, 3); }
        catch (OpenDataException e) { System.out.println(e.getMessage()); }
        try { new OpenMBeanAttributeInfoSupport("x", "x", SimpleType.INTEGER, true,
                false, false, 4, new Integer[]{1,2}); }
        catch (OpenDataException e) { System.out.println(e.getMessage()); }
        try { new OpenMBeanParameterInfoSupport("x", "x",
                ArrayType.getArrayType(SimpleType.STRING), new String[]{"a"}); }
        catch (OpenDataException e) { System.out.println(e.getMessage()); }
        try { new OpenMBeanParameterInfoSupport("x", "x", SimpleType.INTEGER,
                new ImmutableDescriptor("minValue=3", "maxValue=1")); }
        catch (IllegalArgumentException e) {
            System.out.println(e.getCause().getClass().getName() + "/" + e.getMessage());
        }
        try { new OpenMBeanParameterInfoSupport("x", "x", SimpleType.INTEGER,
                new ImmutableDescriptor("defaultValue=bad")); }
        catch (IllegalArgumentException e) {
            System.out.println(e.getMessage());
            for (Throwable cause = e.getCause(); cause != null; cause = cause.getCause())
                System.out.println(cause.getClass().getName());
        }
        OpenType<?> matrix = new ArrayType<>(2, SimpleType.INTEGER);
        for (Object value : new Object[]{new String[][]{{"1"}, {"2", "3"}},
                new String[][]{{"bad"}}, new String[]{"1"}}) {
            try { new OpenMBeanParameterInfoSupport("m", "matrix", matrix,
                    new ImmutableDescriptor(new String[]{"defaultValue"}, new Object[]{value})); }
            catch (IllegalArgumentException e) {
                System.out.println(e.getMessage() + "/" + e.getCause().getClass().getName());
            }
        }
        try { new OpenMBeanParameterInfoSupport("x", "x", SimpleType.INTEGER,
                new ImmutableDescriptor(new String[]{"legalValues", "minValue"},
                        new Object[]{new Integer[]{1, 2}, 1})); }
        catch (IllegalArgumentException e) {
            System.out.println(e.getMessage() + "/" + e.getCause().getClass().getName());
        }
        try { new OpenMBeanParameterInfoSupport(" ", "x", SimpleType.INTEGER); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
    }

    static void operations() {
        javax.management.ImmutableDescriptor descriptor =
                new javax.management.ImmutableDescriptor("units=ms");
        OpenMBeanConstructorInfoSupport constructor = new OpenMBeanConstructorInfoSupport(
                "Sample", "create", null, descriptor);
        OpenMBeanConstructorInfo ctor = constructor;
        System.out.println(ctor + "/" + ctor.getSignature().length + "/" + ctor.hashCode() + "/" +
                ctor.equals(new OpenMBeanConstructorInfoSupport("Sample", "other",
                        new OpenMBeanParameterInfo[0])));
        OpenMBeanParameterInfo[] params = {null};
        OpenMBeanOperationInfoSupport method = new OpenMBeanOperationInfoSupport(
                "elapsed", "get elapsed", params, SimpleType.LONG, 0, descriptor);
        OpenMBeanOperationInfo api = method;
        javax.management.MBeanParameterInfo[] copy = api.getSignature();
        copy[0] = new javax.management.MBeanParameterInfo("other", "long", "test");
        System.out.println(api + "/" + api.getDescription() + "/" + api.getSignature()[0] +
                "/" + api.getReturnType() + "/" + api.getImpact() + "/" + api.hashCode());
        System.out.println((api.getReturnOpenType() == SimpleType.LONG) + "/" +
                (method.getDescriptor().getFieldValue("openType") == SimpleType.LONG) + "/" +
                method.getDescriptor().getFieldValue("units") + "/" +
                api.equals(new OpenMBeanOperationInfoSupport("elapsed", "other", params,
                        SimpleType.LONG, 0)) + "/" +
                api.equals(new OpenMBeanOperationInfoSupport("elapsed", "other", params,
                        SimpleType.LONG, 1)));
        OpenMBeanOperationInfo other = new OpenMBeanOperationInfoSupport(
                "stop", "stop", null, SimpleType.VOID, 1);
        OpenMBeanOperationInfo[] operations = {method, other};
        OpenMBeanInfoSupport bean = new OpenMBeanInfoSupport("Sample", "sample", null,
                new OpenMBeanConstructorInfo[]{ctor}, operations, null, descriptor);
        operations[0] = null;
        OpenMBeanInfo reordered = new OpenMBeanInfoSupport("Sample", "other", null,
                new OpenMBeanConstructorInfo[]{ctor}, new OpenMBeanOperationInfo[]{other, method, method},
                null);
        System.out.println(bean + "/" + bean.equals(reordered) + "/" +
                (bean.hashCode() == reordered.hashCode()));
        bean.getOperations()[0] = null;
        System.out.println(bean.getOperations()[0].getName() + "/" + reordered.getClassName() +
                "/" + reordered.getConstructors().length + "/" + reordered.getAttributes().length +
                "/" + reordered.getNotifications().length);
        OpenMBeanInfo empty = new OpenMBeanInfoSupport(null, null, null, null, null, null);
        System.out.println(empty + "/" + empty.hashCode() + "/" + empty.equals(bean));
        try { new OpenMBeanConstructorInfoSupport(" ", "test", null); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        try { new OpenMBeanOperationInfoSupport("op", "test", null, null, 0); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        try { new OpenMBeanOperationInfoSupport("op", "test", null, SimpleType.VOID, 4); }
        catch (IllegalArgumentException e) { System.out.println(e.getClass().getName()); }
        try {
            new OpenMBeanOperationInfoSupport("op", "test", null, SimpleType.INTEGER, 0,
                    new javax.management.ImmutableDescriptor("openType=other"));
        } catch (IllegalArgumentException e) { System.out.println("conflict"); }
    }

    @SuppressWarnings("deprecation")
    static void allowedNames() throws Exception {
        java.util.List<String> names = OpenType.ALLOWED_CLASSNAMES_LIST;
        String[] legacy = OpenType.ALLOWED_CLASSNAMES;
        System.out.println(names + "/" + names.equals(java.util.Arrays.asList(legacy)));
        try { names.set(0, "changed"); }
        catch (UnsupportedOperationException expected) { System.out.println("read-only"); }
        String original = legacy[0];
        try {
            legacy[0] = "changed";
            System.out.println(names.get(0) + "/" + new Sample(original).getClassName());
            try { new Sample("changed"); }
            catch (OpenDataException expected) { System.out.println("rejected"); }
        } finally {
            legacy[0] = original;
        }
    }

    public static void main(String[] args) throws Exception {
        allowedNames();
        composites();
        data();
        tables();
        arrays();
        operations();
        constraints();
        SimpleType<?>[] all = { SimpleType.VOID, SimpleType.BOOLEAN, SimpleType.CHARACTER,
                SimpleType.BYTE, SimpleType.SHORT, SimpleType.INTEGER, SimpleType.LONG,
                SimpleType.FLOAT, SimpleType.DOUBLE, SimpleType.STRING, SimpleType.BIGDECIMAL,
                SimpleType.BIGINTEGER, SimpleType.DATE, SimpleType.OBJECTNAME };
        for (SimpleType<?> type : all) {
            describe(type);
            System.out.println(type.equals(SimpleType.STRING) + "/" + type.isValue(null) +
                    "/" + type.isValue(2) + "/" + type.hashCode() + "/" + (type.readResolve() == type));
        }
        System.out.println(SimpleType.DATE.isValue(new Date(0)) + "/" +
                SimpleType.DATE.isValue(new SubDate()) + "/" + SimpleType.STRING.isValue("yes"));
        for (String name : new String[]{" java.lang.String ", "[[I", "[Ljava.lang.Long;",
                "javax.management.openmbean.CompositeData", "java.lang.Object", "[[Lbad",
                "[Q", "  ", null}) {
            try {
                describe(new Sample(name));
            } catch (OpenDataException | IllegalArgumentException ex) {
                System.out.println(ex.getClass().getName() + "/" + ex.getMessage());
            }
        }
        try {
            new OverrideName();
        } catch (SecurityException ex) {
            System.out.println(ex.getClass().getName());
        }
        for (Exception ex : new Exception[]{new OpenDataException(), new OpenDataException("detail"),
                new InvalidKeyException("key"), new InvalidOpenTypeException("type"),
                new KeyAlreadyExistsException("duplicate")}) {
            System.out.println(ex.getClass().getName() + "/" + ex.getMessage());
        }
    }
}
