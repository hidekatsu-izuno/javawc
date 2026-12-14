public class ArrayStoreProofProbe {
    static class Item {}
    static final class Child extends Item {}
    static int calls;

    static Item next() {
        calls++;
        return new Item();
    }

    static void write(Item[] a, int i) {
        try {
            a[i] = next();
            System.out.println("stored");
        } catch (RuntimeException ex) {
            System.out.println(ex.getClass().getName());
        }
        System.out.println(calls);
    }

    static void joined(boolean narrow) {
        Object[] a = narrow ? new Child[1] : new Item[1];
        try {
            a[0] = new Item();
            System.out.println("joined");
        } catch (ArrayStoreException ex) {
            System.out.println("narrow");
        }
    }

    static void matrix(Object[][] a) {
        try {
            a[0] = new Object[1];
            System.out.println("matrix");
        } catch (ArrayStoreException ex) {
            System.out.println("matrix narrow");
        }
    }

    static void put(Object[] a, int i, Object value) {
        calls++;
        a[i] = value;
    }

    static void substitute(Object[] a, int i, Object value) {
        if (i == 0) value = new Object();
        a[i] = value;
    }

    static void twoStores(Object[] a, int i, Object value) {
        a[i] = value;
        a[i] = new Item();
    }

    static void throughHelper(Child child) {
        Object[] fresh = new Object[1];
        put(fresh, 0, child);
        System.out.println(fresh[0] == child);
        Object[] items = new StoreItem[1];
        StoreChild element = new StoreChild();
        put(items, 0, element);
        System.out.println(items[0] == element);
        items = new StoreChild[1];
        try { put(items, 0, new StoreItem()); }
        catch (ArrayStoreException ex) { System.out.println("narrowed"); }
        Child[] exact = new Child[1];
        put(exact, 0, child);
        System.out.println(exact[0] == child);
        try { put(exact, 2, child); }
        catch (ArrayIndexOutOfBoundsException ex) { System.out.println("helper bounds"); }
        try { put(exact, 0, new Item()); }
        catch (ArrayStoreException ex) { System.out.println("helper type"); }
        put(exact, 0, null);
        System.out.println(exact[0] == null);
        try { substitute(exact, 0, child); }
        catch (ArrayStoreException ex) { System.out.println("substitution"); }
        try { twoStores(exact, 0, child); }
        catch (ArrayStoreException ex) { System.out.println(exact[0] == child); }
        System.out.println(calls);
    }

    static void fill(Child[] a, Child value) {
        a[0] = value;
    }

    public static void main(String[] args) {
        Child value = new Child();
        Object[] literal = {value, "text", value};
        System.out.println(literal[2] == value);
        Object[] fresh = new Object[1];
        fresh[0] = value;
        System.out.println(fresh[0] == value);
        Child[] children = new Child[1];
        fill(children, value);
        System.out.println(children[0] == value);
        Object[] alias = new Item[1];
        alias[0] = value;
        System.out.println(alias[0] == value);
        alias = children;
        alias[0] = null;
        System.out.println(children[0] == null);
        try {
            alias[0] = new Item();
        } catch (ArrayStoreException ex) {
            System.out.println("reassigned");
        }
        joined(true);
        joined(false);
        write(new Item[1], 0);
        write(children, 0);
        write(children, 1);
        write(null, -1);
        matrix(new String[1][]);
        matrix(new Object[1][]);
        throughHelper(value);
    }
}

class StoreItem {}
final class StoreChild extends StoreItem {}
