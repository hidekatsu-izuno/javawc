import java.lang.reflect.Modifier;

public final class StringBuilderSearchProbe {
    public static void main(String[] args) throws Exception {
        StringBuilder builder = new StringBuilder(200).append("aba😀aba");
        StringBuffer buffer = new StringBuffer(200).append("aba😀aba");
        System.out.println("positions:" + builder.indexOf("aba") + ":" + builder.indexOf("aba", 1) +
            ":" + builder.lastIndexOf("aba") + ":" + builder.lastIndexOf("aba", 4));
        System.out.println("utf16:" + builder.indexOf("😀") + ":" + builder.lastIndexOf("😀", 3) +
            ":" + builder.indexOf("\uDE00"));
        System.out.println("empty:" + builder.indexOf("", -7) + ":" + builder.indexOf("", 400) +
            ":" + builder.lastIndexOf("", -7) + ":" + builder.lastIndexOf("", 400));
        System.out.println("buffer:" + buffer.indexOf("ba", 2) + ":" + buffer.indexOf("ba") +
            ":" + buffer.lastIndexOf("ba", 5) + ":" + buffer.lastIndexOf("ba"));
        builder.setLength(3);
        buffer.delete(3, 8);
        System.out.println("logical length:" + builder.indexOf("😀") + ":" + builder.indexOf("\0") +
            ":" + buffer.lastIndexOf("😀") + ":" + buffer.lastIndexOf("\0"));
        builder.append("aba");
        System.out.println("overlap:" + builder.lastIndexOf("aba") + ":" + builder.indexOf("abaa"));
        try { builder.indexOf(null, 100); }
        catch (NullPointerException e) { System.out.println("null forward"); }
        try { buffer.lastIndexOf(null, -10); }
        catch (NullPointerException e) { System.out.println("null backward"); }
        System.out.println("synchronized:" +
            Modifier.isSynchronized(StringBuffer.class.getMethod("indexOf", String.class).getModifiers()) + ":" +
            Modifier.isSynchronized(StringBuffer.class.getMethod("indexOf", String.class, int.class).getModifiers()) + ":" +
            Modifier.isSynchronized(StringBuffer.class.getMethod("lastIndexOf", String.class).getModifiers()) + ":" +
            Modifier.isSynchronized(StringBuffer.class.getMethod("lastIndexOf", String.class, int.class).getModifiers()));
    }
}
