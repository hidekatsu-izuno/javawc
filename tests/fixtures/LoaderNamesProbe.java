public class LoaderNamesProbe extends ClassLoader {
    static String describe(String name) {
        if (name == null) return "-";
        if (name.length() > 100) return name.length() + "/" + name.hashCode();
        return name.replace((char) 0, '#');
    }

    int calls;
    String requested;

    @Override
    public Class<?> loadClass(String name) throws ClassNotFoundException {
        calls++;
        requested = name;
        if ("wrong".equals(name)) return Integer.class;
        if ("none".equals(name)) return null;
        if ("primitive".equals(name) || "int".equals(name)) return int.class;
        if ("void".equals(name)) return void.class;
        if ("java.lang.String".equals(name)) return String.class;
        throw new ClassNotFoundException("loader:" + name);
    }

    void lookup(String name) {
        calls = 0;
        requested = null;
        try {
            System.out.println("found " + Class.forName(name, false, this).getName());
        } catch (ClassNotFoundException | LinkageError | NullPointerException e) {
            System.out.println(e.getClass().getName() + " " + describe(e.getMessage()));
        }
        System.out.println("calls " + calls + " " + describe(requested));
    }

    void initiated(String name) {
        try {
            Class<?> value = findLoadedClass(name);
            System.out.println(value == null ? "absent" : value.getName());
        } catch (NullPointerException e) {
            System.out.println("null name");
        }
    }

    public static void main(String[] args) {
        LoaderNamesProbe loader = new LoaderNamesProbe();
        loader.initiated(null);
        for (String name : new String[]{
                "", ".", "a.", ".a", "a..b", "a/b", "ab;c", "ab[c", "a\0b", "a\0", "a\0.b", "\0a",
                "wrong", "none", "primitive", "int", "java.lang.NoSuchClass", "[Ljava.lang.NoSuchClass;",
                "[Lwrong;", "[Lnone;", "[La.;", "[La\0b;", "void", "[Lint;", "[[Lint;", "[Lvoid;",
                "a\ud800b", "a\udc00b", "java.lang.String[]", "[Ljava/lang/String;", "[L;", "[V", "[]",
                "[[I", "[[Ljava.lang.String;", "java.lang.String"}) {
            System.out.println("lookup " + describe(name));
            loader.lookup(name);
            loader.initiated(name);
        }
        loader.initiated(null);
        for (char unit : new char[]{'a', '\u0080', '\u0800'}) {
            int width = unit == 'a' ? 1 : unit == 128 ? 2 : 3;
            for (int n : new int[]{65535 / width, 65535 / width + 1}) {
                char[] units = new char[n];
                java.util.Arrays.fill(units, unit);
                String value = new String(units);
                loader.lookup(value);
                loader.lookup("a.b" + value + "xyz");
            }
        }
        char[] leaf = new char[65532];
        java.util.Arrays.fill(leaf, 'x');
        loader.lookup("[L" + new String(leaf) + ";");
        loader.lookup("[[L" + new String(leaf) + ";");
    }
}
