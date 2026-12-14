import java.time.DayOfWeek;
import java.time.Month;
import java.time.temporal.ChronoField;
import java.time.temporal.ChronoUnit;

public class EnumValuesProbe {
    enum Menu {
        SOUP, SALAD, RICE { int price() { return 2; } };
        int price() { return 1; }
    }
    enum Early {
        FIRST;
        final boolean caught;
        Early() {
            boolean sawNull = false;
            try { System.out.println(Early.values().length); }
            catch (NullPointerException expected) { sawNull = true; }
            caught = sawNull;
        }
    }
    static int calls;
    static class Other {
        static String[] values() {
            calls++;
            return new String[3];
        }
    }
    static int length() {
        Month[] all = Month.values();
        return all.length;
    }
    static Menu item(int index) { return Menu.values()[index]; }
    static Month dynamic(int index) { return Month.values()[index]; }
    public static void main(String[] args) {
        System.out.println(Menu.values().length);
        System.out.println(item(1) == Menu.SALAD);
        try { System.out.println(item(-1)); }
        catch (ArrayIndexOutOfBoundsException expected) { System.out.println("item"); }
        System.out.println(Menu.values()[2] == Menu.RICE);
        System.out.println(Menu.values()[2].price());
        Menu[] copy = Menu.values();
        copy[1] = null;
        System.out.println(Menu.values()[1] == Menu.SALAD);
        System.out.println(copy != Menu.values());
        try { System.out.println(Menu.values()[3]); }
        catch (ArrayIndexOutOfBoundsException expected) { System.out.println("menu"); }
        System.out.println(Early.FIRST.caught);
        System.out.println(Early.values().length);
        System.out.println(length());
        System.out.println(DayOfWeek.values().length);
        System.out.println(DayOfWeek.values()[0] == DayOfWeek.MONDAY);
        System.out.println(Month.values()[11] == Month.DECEMBER);
        System.out.println(ChronoUnit.values()[0] == ChronoUnit.NANOS);
        System.out.println(Month.values() == Month.values());
        Month[] all = Month.values();
        all[0] = Month.JULY;
        System.out.println(Month.values()[0] == Month.JANUARY);
        System.out.println(dynamic(5) == Month.JUNE);
        try { System.out.println(Month.values()[-1]); }
        catch (ArrayIndexOutOfBoundsException expected) { System.out.println("negative"); }
        try { System.out.println(Month.values()[12]); }
        catch (ArrayIndexOutOfBoundsException expected) { System.out.println("large"); }
        for (ChronoField field : ChronoField.values()) {
            if (ChronoField.valueOf(field.name()) != field) throw new AssertionError();
        }
        System.out.println(Other.values().length);
        System.out.println(calls);
    }
}
