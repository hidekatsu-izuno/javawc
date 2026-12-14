import java.lang.foreign.MemoryLayout;
import java.lang.foreign.SequenceLayout;
import java.util.Arrays;
import static java.lang.foreign.MemoryLayout.sequenceLayout;
import static java.lang.foreign.ValueLayout.*;

public class ForeignSequenceProbe {
    private static void show(SequenceLayout layout) {
        System.out.println(layout.elementCount() + " " + layout.byteSize() + " "
                + layout.byteAlignment() + " " + layout.name().orElse("-") + " "
                + layout.toString());
    }

    private static void shape(SequenceLayout source, long... dimensions) {
        try {
            SequenceLayout result = source.reshape(dimensions);
            show(result);
            System.out.println(result.flatten().equals(source.flatten()));
        } catch (IllegalArgumentException expected) {
            System.out.println("shape");
        } catch (NullPointerException expected) {
            System.out.println("null");
        }
        System.out.println(Arrays.toString(dimensions));
    }

    private static void create(long count, MemoryLayout element) {
        try {
            show(sequenceLayout(count, element));
        } catch (IllegalArgumentException expected) {
            System.out.println("invalid");
        } catch (NullPointerException expected) {
            System.out.println("null");
        }
    }

    public static void main(String[] args) {
        SequenceLayout row = sequenceLayout(4, JAVA_INT).withName("row");
        SequenceLayout table = sequenceLayout(3, row).withName("table").withByteAlignment(16);
        show(row);
        show(table);
        show(table.withElementCount(2));
        show(table.flatten());
        System.out.println(table.elementLayout() == row);
        System.out.println(row.elementLayout() == JAVA_INT);
        System.out.println(table.withoutName().name().isPresent());
        MemoryLayout generic = table;
        MemoryLayout renamed = generic.withName("copy").withByteAlignment(8);
        System.out.println(renamed.toString());
        SequenceLayout equal = sequenceLayout(3, sequenceLayout(4, JAVA_INT).withName("row"))
                .withByteAlignment(16).withName("table");
        System.out.println(table.equals(equal) + " " + (table.hashCode() == equal.hashCode()));
        System.out.println(table.equals(table.withoutName()) + " "
                + table.equals(table.withElementCount(5)) + " " + table.equals(renamed));
        System.out.println(table.equals(null) + " " + table.equals(JAVA_INT));

        shape(table, 2, -1, 3);
        shape(table, 12);
        shape(table, -1, 5);
        shape(table, -1, -1);
        shape(table, 0, 12);
        shape(table, -2);
        shape(table);
        shape(table, (long[]) null);
        shape(sequenceLayout(0, JAVA_BYTE), -1, 2);
        create(0, JAVA_LONG);
        create(2, sequenceLayout(0, JAVA_INT));
        create(Long.MAX_VALUE, JAVA_BYTE);
        create(Long.MAX_VALUE / 4, JAVA_INT);
        create(Long.MAX_VALUE, JAVA_LONG);
        create(-1, JAVA_BYTE);
        create(1, null);
        create(1, JAVA_SHORT.withByteAlignment(4));
        create(2, sequenceLayout(3, JAVA_INT).withByteAlignment(8));
        try {
            table.withElementCount(Long.MAX_VALUE);
        } catch (IllegalArgumentException expected) {
            System.out.println("overflow");
        }
        try {
            table.withName(null);
        } catch (NullPointerException expected) {
            System.out.println("null-name");
        }
        for (long alignment : new long[] {-8, 0, 1, 2, 3, 4, 8, 12, 32}) {
            try {
                show(table.withByteAlignment(alignment));
            } catch (IllegalArgumentException expected) {
                System.out.println("alignment");
            }
        }
    }
}
