import java.text.*;
import java.util.*;

public class MessageAttributeProbe {
    static final MessageFormat.Field ARG = MessageFormat.Field.ARGUMENT;
    static final NumberFormat.Field INT = NumberFormat.Field.INTEGER;
    static void show(String pattern, Object... values) {
        MessageFormat fmt = new MessageFormat(pattern, Locale.US);
        AttributedCharacterIterator it = fmt.formatToCharacterIterator(values);
        System.out.println(pattern + " " + it.getBeginIndex() + ":" + it.getEndIndex());
        System.out.println(it.getAllAttributeKeys().size() + " " + it.getAllAttributeKeys().contains(ARG));
        for (char ch = it.first(); ch != CharacterIterator.DONE; ch = it.next()) {
            System.out.println((int)ch + " " + it.getIndex() + " " + it.getAttribute(ARG)
                + " " + it.getRunStart() + ":" + it.getRunLimit()
                + " " + it.getRunStart(ARG) + ":" + it.getRunLimit(ARG)
                + " " + it.getRunStart(Collections.singleton(INT)) + ":" + it.getRunLimit(Collections.singleton(INT))
                + " " + (it.getAttribute(INT) == INT) + " " + it.getAttributes().size());
        }
        System.out.println(it.getRunStart() + ":" + it.getRunLimit() + " " + it.getAttribute(ARG));
        AttributedCharacterIterator copy = (AttributedCharacterIterator)it.clone();
        System.out.println((int)copy.previous() + " " + copy.getIndex() + " " + it.getIndex());
    }
    public static void main(String[] args) {
        TimeZone.setDefault(TimeZone.getTimeZone("UTC"));
        show("[{0,date,yyyy-MM-dd HH:mm:ss.SSS XXX}]", new Date(0));
        AttributedCharacterIterator it = new MessageFormat("{0,date,yyyy}", Locale.US)
            .formatToCharacterIterator(new Object[]{new Date(0)});
        System.out.println(it.getAttribute(DateFormat.Field.YEAR) == DateFormat.Field.YEAR);
        System.out.println(DateFormat.Field.YEAR.getCalendarField());
        MessageFormat live = new MessageFormat("{0,date,yyyy} [{1,number,000}]", Locale.US);
        live.getFormats();
        AttributedCharacterIterator edited = live.formatToCharacterIterator(new Object[]{new Date(0), 12});
        System.out.println(edited.getAttribute(DateFormat.Field.YEAR) == DateFormat.Field.YEAR);
        edited.setIndex(6);
        System.out.println(edited.getAttribute(INT) == INT);
        System.out.println(edited.getRunStart(INT) + ":" + edited.getRunLimit(INT));
        show("{1,choice,0#empty|1#{0,number,000}}", 42, 1);
        show("empty");
        show("");
        show("{0}{0}/{2} {1} {5}", "🌸", null, "two");
        show("|{1}|{0}|", "x", "");
        show("a{0,number,#,##0.00}b", -1345.5);
        show("{0,number,percent}{1}", 0.25, 37);
    }
}
