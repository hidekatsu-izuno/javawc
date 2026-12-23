import java.text.*;
import java.util.Calendar;

public class TextFieldProbe extends DateFormat.Field {
    TextFieldProbe() { super("custom", -1); }
    public static void main(String[] args) throws Exception {
        for (int i = 0; i < Calendar.FIELD_COUNT; i++) {
            DateFormat.Field field = DateFormat.Field.ofCalendarField(i);
            System.out.println(field == null ? "none" : field.toString() + "/" + field.getCalendarField());
        }
        for (int bad : new int[] { -1, Calendar.FIELD_COUNT }) {
            try { DateFormat.Field.ofCalendarField(bad); }
            catch (IllegalArgumentException expected) { System.out.println("range"); }
        }
        TextFieldProbe a = new TextFieldProbe();
        System.out.println(a.equals(a) + "/" + a.equals(new TextFieldProbe()));
        System.out.println(a.hashCode() == System.identityHashCode(a));
        try { a.readResolve(); }
        catch (java.io.InvalidObjectException expected) { System.out.println("subclass"); }
        System.out.println(new ParseException("bad", 4).getErrorOffset());
        System.out.println(ParseException.class.getConstructor(String.class, int.class).getParameterCount());
    }
}
