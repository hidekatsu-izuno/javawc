import java.text.ListFormat;
import java.util.Arrays;
import java.util.Locale;

public class ListFormatProbe {
    public static void main(String[] args) throws Exception {
        Locale.setDefault(Locale.US);
        System.out.println(ListFormat.getInstance().format(Arrays.asList("A", "B")));
        for (ListFormat.Type type : ListFormat.Type.values()) {
            for (ListFormat.Style style : ListFormat.Style.values()) {
                ListFormat format = ListFormat.getInstance(Locale.US, type, style);
                System.out.println(type.name() + "/" + style.name());
                System.out.println(format.format(Arrays.asList("A","B","C","D")));
                String[] patterns = format.getPatterns();
                patterns[0] = "changed";
                for (String pattern : format.getPatterns()) System.out.println(pattern);
            }
        }
        ListFormat en = ListFormat.getInstance(Locale.US, ListFormat.Type.valueOf("OR"), ListFormat.Style.valueOf("FULL"));
        System.out.println(en.parse("a, b, or c"));
        ListFormat ja = ListFormat.getInstance(Locale.JAPAN, ListFormat.Type.STANDARD, ListFormat.Style.FULL);
        System.out.println(ja.format(Arrays.asList("甲", "乙", "丙")));
        System.out.println(ja.getLocale().toLanguageTag());
        ListFormat copy = ListFormat.getInstance(Locale.JAPAN, ListFormat.Type.STANDARD, ListFormat.Style.FULL);
        System.out.println(ja.equals(copy));
        System.out.println(ja.equals(en));
        System.out.println(ja.hashCode() == copy.hashCode());
        java.text.AttributedCharacterIterator it = en.formatToCharacterIterator(Arrays.asList("a", "b"));
        System.out.println(it.getEndIndex());
        System.out.println(it.getAttribute(java.text.MessageFormat.Field.ARGUMENT));
        String[] custom = {"from {0}: {1}", "{0} / {1}", "{0} and {1} done", "", ""};
        ListFormat fmt = ListFormat.getInstance(custom);
        custom[0] = "changed";
        System.out.println(fmt.format(Arrays.asList("a", "b", "c", "d")));
        System.out.println(fmt.parse("from a: b / c and d done"));
        System.out.println(fmt.format(Arrays.asList("a", "b")));
        try { ListFormat.getInstance(custom); } catch (IllegalArgumentException ok) { System.out.println("invalid"); }
    }
}
