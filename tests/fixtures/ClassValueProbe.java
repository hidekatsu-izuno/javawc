public class ClassValueProbe {
    static class Passive {
        static { System.out.println("initialized"); }
    }
    static class Values extends ClassValue<String> {
        int calls;
        protected String computeValue(Class<?> type) {
            System.out.println(type.getName() + ":" + ++calls);
            if (type == void.class) return null;
            if (type == int.class && calls == 1) throw new IllegalStateException("retry");
            return type.getName() + calls;
        }
    }
    static class Nested extends ClassValue<Integer> {
        int calls;
        int mode;
        Nested(int mode) { this.mode = mode; }
        protected Integer computeValue(Class<?> type) {
            int result = ++calls;
            if (result == 1) {
                if (mode == 0) remove(type);
                else {
                    System.out.println(get(type));
                    if (mode == 2) throw new IllegalArgumentException("lost");
                    if (mode == 3) remove(type);
                }
            }
            return result;
        }
    }
    static class Loader extends ClassLoader {
        Class<?> define() throws Exception {
            try (java.io.InputStream in = ClassValueProbe.class.getResourceAsStream("/ClassValueTarget.bin")) {
                java.io.ByteArrayOutputStream out = new java.io.ByteArrayOutputStream();
                byte[] buffer = new byte[4096];
                int count;
                while ((count = in.read(buffer)) != -1) out.write(buffer, 0, count);
                byte[] bytes = out.toByteArray();
                return defineClass("ClassValueTarget", bytes, 0, bytes.length);
            }
        }
    }
    static class Checked extends ClassValue<String> {
        @SuppressWarnings("unchecked")
        static <E extends Throwable> String fail(Throwable failure) throws E {
            throw (E) failure;
        }
        protected String computeValue(Class<?> type) {
            return Checked.<RuntimeException>fail(new Exception("checked"));
        }
    }
    public static void main(String[] args) throws Exception {
        Values a = new Values();
        Values b = new Values();
        try { a.get(int.class); } catch (IllegalStateException ex) { System.out.println(ex.getMessage()); }
        System.out.println(a.get(int.class));
        System.out.println(a.get(Passive.class) == a.get(Passive.class));
        System.out.println(b.get(Passive.class));
        a.remove(Passive.class);
        System.out.println(a.get(Passive.class));
        System.out.println(b.get(Passive.class));
        System.out.println(a.get(Passive[][].class));
        System.out.println(a.get(void.class));
        System.out.println(a.get(void.class));
        a.remove(void.class);
        System.out.println(a.get(void.class));
        try { a.get(null); } catch (NullPointerException ex) { System.out.println("null get"); }
        try { a.remove(null); } catch (NullPointerException ex) { System.out.println("null remove"); }
        Class<?> left = new Loader().define();
        Class<?> right = new Loader().define();
        String first = a.get(left);
        String second = a.get(right);
        System.out.println(first != second);
        System.gc();
        System.out.println(a.get(left) == first);
        a.remove(left);
        System.out.println(a.get(right) == second);
        System.out.println(a.get(left) == first);
        try { new Checked().get(String.class); }
        catch (Throwable ex) {
            System.out.println(ex.getClass().getName());
            System.out.println(ex.getCause());
        }
        for (int mode = 0; mode <= 3; mode++) {
            Nested nested = new Nested(mode);
            try { System.out.println(nested.get(String.class)); }
            catch (IllegalArgumentException ex) { System.out.println(ex.getMessage()); }
            System.out.println(nested.get(String.class) + "/" + nested.calls);
        }
    }
}

class ClassValueTarget {
    static { System.out.println("dynamic class initialized"); }
}
