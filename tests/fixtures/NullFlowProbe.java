public class NullFlowProbe {
    static String text;
    static String[] names;
    String field;
    NullFlowProbe a, b, c, d, e, f;

    static String fetch() { return null; }
    static int index() { return 0; }

    static void check(String first, String second, boolean flag, int which) {
        String[] items = {null, null};
        NullFlowProbe node = new NullFlowProbe();
        try {
            switch (which) {
                case 0: first.substring(flag ? 0 : 1); break;
                case 1: (flag ? first : second).length(); break;
                case 2: (flag ? first : first).length(); break;
                case 3: text.substring(flag ? 0 : 1, flag ? 2 : 3); break;
                case 4: fetch().substring(flag ? 0 : 1); break;
                case 5: names[flag ? 0 : 1].length(); break;
                case 6:
                    if (flag) {
                        first = null;
                        return;
                    }
                    first.length();
                    break;
                case 7: first.length(); break;
                case 8: (flag ? fetch() : fetch()).length(); break;
                case 9:
                    if (flag) second = null;
                    second.length();
                    break;
                case 10: (flag ? text : text).length(); break;
                case 11: items[flag ? 0 : 1].length(); break;
                case 12: first.substring((flag ? second : first) == null ? 1 : 2); break;
                case 13: (flag ? node : node).field.length(); break;
                case 14: (flag ? items : items)[0].length(); break;
                case 15: items[index()].length(); break;
                case 16: items[0].substring(flag ? 1 : 0); break;
                case 17:
                    node.a = node.b = node.c = node.d = node.e = node;
                    node.a.b.c.d.e.f.toString();
                    break;
                case 18:
                    for (int i = 0; i < 2; i++) {
                        if (i == 1) first.length();
                        first = null;
                    }
                    break;
                case 19:
                    try {
                        if (flag) first = null;
                        throw new IllegalArgumentException();
                    } catch (IllegalArgumentException caught) {
                        first.length();
                    }
                    break;
            }
        } catch (NullPointerException failure) {
            System.out.println(which + " " + failure.getMessage());
        }
    }

    public static void main(String[] args) {
        for (int i = 0; i < 20; i++) {
            check(null, null, false, i);
            check(null, null, true, i);
        }
    }
}
