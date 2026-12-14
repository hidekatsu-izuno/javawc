public class RepeatedWorkProbe {
    interface Value { int read(); }
    static class Base implements Value {
        public int read() { return 7; }
    }
    static class Child extends Base {}
    static class OverrideValue extends Child {
        public int read() { return 11; }
    }
    static class Leaf extends OverrideValue {}

    static int read(Value value) { return value.read(); }

    static void text(String a, String b) {
        System.out.println(a.equals(a));
        System.out.println(a.equals(b));
        System.out.println(a.equals(null));
        System.out.println(a.concat("") == a);
    }

    public static void main(String[] args) {
        String a = new String(new char[4096]);
        text(a, new String(a.toCharArray()));
        text("", "x");
        try {
            a.concat(null);
            throw new AssertionError();
        } catch (NullPointerException expected) {
            System.out.println("null argument");
        }
        try {
            text(null, a);
            throw new AssertionError();
        } catch (NullPointerException expected) {
            System.out.println("null receiver");
        }
        Object[] children = new Child[4096];
        Object[] parents = new Base[4096];
        children[0] = new Child();
        children[4095] = new Leaf();
        System.arraycopy(children, 0, parents, 0, children.length);
        System.out.println(parents[0] == children[0]);
        System.out.println(parents[4095] == children[4095]);
        parents[0] = new OverrideValue();
        parents[1] = new Base();
        try {
            System.arraycopy(parents, 0, children, 0, parents.length);
            throw new AssertionError();
        } catch (ArrayStoreException expected) {
            System.out.println(children[0] == parents[0]);
            System.out.println(children[1] == null);
        }
        for (Value value : new Value[]{new Base(), new Child(), new OverrideValue(), new Leaf()})
            System.out.println(read(value));
    }
}
