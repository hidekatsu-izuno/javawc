import java.io.Serializable;
import java.lang.reflect.Field;
import java.util.Arrays;
import java.util.Collections;
import java.util.Comparator;
import java.util.List;

public final class StringCaseOrderProbe {
    @SuppressWarnings({"rawtypes", "unchecked"})
    public static void main(String[] args) throws Exception {
        Comparator<String> order = String.CASE_INSENSITIVE_ORDER;
        Field field = String.class.getField("CASE_INSENSITIVE_ORDER");
        System.out.println(order == String.CASE_INSENSITIVE_ORDER && order == field.get(null));
        System.out.println(field.getType() == Comparator.class && order instanceof Serializable);
        System.out.println(order.getClass().getName());
        for (String[] pair : new String[][] {
                {"Mars", "mars"}, {"z", "B"}, {"Straße", "STRASSE"}, {"\u212a", "k"},
                {"\u0130", "i"}, {"\u03c2", "\u03a3"}, {"\ud801\udc00", "\ud801\udc28"},
                {"A", "aBc"}, {"\ud800", "\ud801"}
        }) {
            System.out.println(order.compare(pair[0], pair[1]) + ":" + pair[0].compareToIgnoreCase(pair[1]));
        }
        List<String> words = Arrays.asList("Z", "a", "B", "A", "b");
        Collections.sort(words, order);
        System.out.println(words);
        try {
            Comparator raw = order;
            raw.compare(Integer.valueOf(1), "text");
        } catch (ClassCastException expected) {
            System.out.println("checked bridge");
        }
        try {
            order.compare("text", null);
        } catch (NullPointerException expected) {
            System.out.println("null rejected");
        }
    }
}
