public class RecordProbe {
    record Primitives(boolean flag, byte b, short s, char c, int i, long l, float f, double d) {}
    record Reference(String name, int[] items) {}
    record Empty() {}
    public record Box<T>(T value, int[][] counts) {}
    record Accessor(int value) {
        public int value() { return value + 100; }
    }

    public static void main(String[] args) {
        var value = new Primitives(true, (byte) -8, (short) 91, 'λ', -123, 4294967297L,
                Float.NaN, -0.0);
        var equal = new Primitives(true, (byte) -8, (short) 91, 'λ', -123, 4294967297L,
                0.0f / 0.0f, -0.0);
        var different = new Primitives(true, (byte) -8, (short) 91, 'λ', -123, 4294967297L,
                Float.NaN, 0.0);
        System.out.println(value);
        System.out.println(value.equals(equal));
        System.out.println(value.hashCode());
        System.out.println(value.hashCode() == equal.hashCode());
        System.out.println(value.equals(different));
        System.out.println(value.equals(null));
        System.out.println(value.equals(new Empty()));

        var array = new int[] { 1 };
        var reference = new Reference(new String("java"), array);
        System.out.println(reference.equals(new Reference(new String("java"), array)));
        System.out.println(reference.equals(new Reference("java", new int[] { 1 })));
        System.out.println(new Reference(null, null));
        System.out.println(new Reference(null, null).hashCode());

        record Local(int count) {}
        System.out.println(new Local(17));
        System.out.println(new Record$TopLevel(19));
        System.out.println(new Accessor(23));
        System.out.println(new Accessor(23).value());
        System.out.println(new Accessor(23).hashCode());
        System.out.println(new Empty());
        System.out.println(new Empty().equals(new Empty()));
        System.out.println(new Empty().hashCode());

        System.out.println(Box.class.isRecord());
        System.out.println(Record.class.isRecord());
        System.out.println(Box[].class.isRecord());
        System.out.println(int.class.isRecord());
        System.out.println(Empty.class.getRecordComponents().length);
        System.out.println(String.class.getRecordComponents() == null);
        var components = Box.class.getRecordComponents();
        for (var component : components) {
            System.out.println(component.getName());
            System.out.println(component.getType().getName());
            System.out.println(component.getGenericSignature());
            System.out.println(component.getDeclaringRecord() == Box.class);
            System.out.println(component);
        }
        System.out.println(components[0].getAccessor().getName());
        components[0] = null;
        System.out.println(Box.class.getRecordComponents()[0].getName());
    }
}

record Record$TopLevel(int value) {}
