import java.text.MessageFormat;
import java.text.ParsePosition;
import java.util.*;

public class MessageListProbe {
    static void show(MessageFormat format, Object input) {
        try {
            String text = format.format(new Object[]{input});
            ParsePosition pos = new ParsePosition(0);
            Object[] values = format.parse(text, pos);
            System.out.println(text + " -> " + (values == null ? "-" : values[0]) + " @" + pos.getIndex());
        } catch (IllegalArgumentException failure) {
            System.out.println(failure.getMessage());
        }
    }

    public static void main(String[] args) {
        if (args.length > 0) {
            for (String tag : args) {
                var locale = Locale.forLanguageTag(tag);
                for (String type : List.of("list", "list,or", "list,unit")) {
                    var format = new MessageFormat("{0," + type + "}", locale);
                    System.out.println(tag + " " + type + " " + format.toPattern());
                    show(format, new Object[]{"A", "B"});
                    show(format, new Object[]{"A", "B", "C"});
                    show(format, new Object[]{"A", "B", "C", "D", "E"});
                }
            }
            return;
        }
        for (var locale : List.of(Locale.US, Locale.UK, Locale.GERMANY, Locale.JAPAN, Locale.FRANCE,
                Locale.forLanguageTag("ar"), Locale.forLanguageTag("zh-Hant-TW"), Locale.ROOT)) {
            for (var type : List.of("list", "LIST,OR", "list,unit")) {
                var format = new MessageFormat("{0," + type + "}", locale);
                System.out.println(locale + " " + format.toPattern());
                show(format, List.of("one"));
                show(format, new String[]{"x", "y"});
                show(format, List.of("A", "B", "C"));
                show(format, new Object[]{"🍎", "梨", "🍓", "grape", "peach"});
            }
        }
        var format = new MessageFormat("{0,list}", Locale.US);
        show(format, new Object[]{42, null, "🌸", 1.25});
        show(format, List.of());
        show(format, 1);
        show(format, new int[]{1, 2});
        show(format, null);
        try { format.applyPattern("{0,list,unknown}"); }
        catch (IllegalArgumentException failure) { System.out.println(failure.getMessage()); }
        System.out.println(MessageFormat.format("[{0,list}] {1}", List.of("A", "B"), "ok"));
    }
}
