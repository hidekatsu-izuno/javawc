public class EnumNameIndexProbe {
    enum Key {
        VALUE_A { int tag() { return 123; } },
        VALUE_B, VALUE_C, VALUE_D, VALUE_E, VALUE_F, VALUE_G, VALUE_H,
        VALUE_I, VALUE_J, VALUE_K, VALUE_L, VALUE_M, VALUE_N, VALUE_O, VALUE_P,
        VALUE_Q, VALUE_R, VALUE_S, VALUE_T, VALUE_U, VALUE_V, VALUE_W, VALUE_X,
        VALUE_日, VALUE_本, VALUE_Aa, VALUE_BB;
        int count;
        int tag() { return ordinal(); }
    }
    enum Small { A, B }
    public static void main(String[] args) {
        Key[] all = Key.class.getEnumConstants();
        for (Key key : all) {
            String name = new String(key.name().toCharArray());
            Key match = Key.valueOf(name);
            match.count++;
            System.out.println(match == key && key == Enum.valueOf(Key.class, name));
            System.out.println(key.tag() + key.count);
        }
        for (String s : new String[]{"", "VALUE", "VALUE_", "VALUE_AA", "VALUE_Z", "VALUE_a", null}) {
            try { System.out.println(Key.valueOf(s)); }
            catch (IllegalArgumentException e) { System.out.println("missing"); }
            catch (NullPointerException e) { System.out.println("null"); }
        }
        System.out.println(Small.valueOf("B") == Small.B);
    }
}
