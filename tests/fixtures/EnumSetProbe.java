import java.util.ArrayList;
import java.util.Collection;
import java.util.EnumSet;
import java.util.Iterator;

public class EnumSetProbe {
    enum Color {
        RED,
        GREEN { public String toString() { return "g"; } },
        BLUE
    }
    enum Empty {}
    enum Large {
        E0, E1, E2, E3, E4, E5, E6, E7, E8, E9,
        E10, E11, E12, E13, E14, E15, E16, E17, E18, E19,
        E20, E21, E22, E23, E24, E25, E26, E27, E28, E29,
        E30, E31, E32, E33, E34, E35, E36, E37, E38, E39,
        E40, E41, E42, E43, E44, E45, E46, E47, E48, E49,
        E50, E51, E52, E53, E54, E55, E56, E57, E58, E59,
        E60, E61, E62, E63, E64, E65, E66, E67, E68, E69
    }

    static void print(EnumSet<?> values) {
        for (Enum<?> value : values) {
            System.out.print(value.name());
            System.out.print(' ');
        }
        System.out.println(values.size());
    }

    @SuppressWarnings({"rawtypes", "unchecked"})
    public static void main(String[] args) {
        Color[] first = Color.class.getEnumConstants();
        first[0] = Color.BLUE;
        System.out.println(Color.class.getEnumConstants()[0].name());
        System.out.println(Color.GREEN.getDeclaringClass() == Color.class);
        System.out.println(String.class.getEnumConstants() == null);
        System.out.println(Color.class.getEnumConstants().getClass() == Color[].class);
        System.out.println(Empty.class.getEnumConstants().length);
        EnumSet<Color> colors = EnumSet.of(Color.BLUE, Color.GREEN, Color.GREEN);
        print(colors);
        System.out.println(colors.getClass().getName());
        print(EnumSet.complementOf(colors));
        print(EnumSet.range(Color.RED, Color.GREEN));
        EnumSet<Color> clone = colors.clone();
        Iterator<Color> cursor = clone.iterator();
        System.out.println(cursor.next().name());
        cursor.remove();
        print(clone);
        print(colors);
        Collection<Color> list = new ArrayList<>();
        list.add(Color.GREEN);
        list.add(Color.RED);
        list.add(Color.GREEN);
        print(EnumSet.copyOf(list));
        System.out.println(colors.addAll(list));
        System.out.println(colors.containsAll(list));
        clone.add(Color.RED);
        System.out.println(colors.retainAll(clone));
        print(colors);
        System.out.println(colors.removeAll(clone));
        System.out.println(colors.isEmpty());
        System.out.println(colors.contains(null));
        System.out.println(colors.remove(Large.E0));
        try {
            ((EnumSet) colors).add(Large.E0);
        } catch (ClassCastException ex) {
            System.out.println("different");
        }
        try {
            colors.add(null);
        } catch (NullPointerException ex) {
            System.out.println("null");
        }
        EnumSet<Large> all = EnumSet.allOf(Large.class);
        System.out.println(all.getClass().getName());
        System.out.println(all.size());
        System.out.println(all.contains(Large.E64));
        all.remove(Large.E64);
        print(EnumSet.complementOf(all));
        all.clear();
        System.out.println(all.isEmpty());
        print(EnumSet.complementOf(EnumSet.noneOf(Empty.class)));
    }
}
