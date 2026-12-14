import java.lang.foreign.MemoryLayout;
import java.lang.foreign.MemoryLayout.PathElement;
import java.lang.foreign.SequenceLayout;
import java.lang.foreign.StructLayout;
import java.lang.foreign.UnionLayout;
import static java.lang.foreign.MemoryLayout.*;
import static java.lang.foreign.MemoryLayout.PathElement.*;
import static java.lang.foreign.ValueLayout.*;

public class ForeignPathProbe {
    private static void describe(PathElement step, PathElement equal, PathElement other) {
        System.out.println(step.toString() + " " + step.hashCode() + " "
                + step.equals(equal) + " " + step.equals(other) + " " + step.equals(null));
    }

    private static void path(MemoryLayout layout, PathElement... steps) {
        try {
            System.out.println(layout.byteOffset(steps));
        } catch (IllegalArgumentException expected) {
            System.out.println("invalid-offset");
        } catch (NullPointerException expected) {
            System.out.println("null-offset");
        }
        try {
            MemoryLayout selected = layout.select(steps);
            System.out.println(selected.name().orElse("-") + " " + selected.byteSize()
                    + " " + (selected == layout));
        } catch (IllegalArgumentException expected) {
            System.out.println("invalid-selection");
        } catch (NullPointerException expected) {
            System.out.println("null-selection");
        }
    }

    private static void invalidFactories() {
        try {
            groupElement((String) null);
        } catch (NullPointerException expected) {
            System.out.println("null-name");
        }
        try {
            groupElement(-1);
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            sequenceElement(Long.MIN_VALUE);
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            sequenceElement(-1, 2);
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            sequenceElement(2, 0);
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
    }

    public static void main(String[] args) {
        describe(groupElement("row"), groupElement("row"), groupElement("field"));
        describe(groupElement(2), groupElement(2), sequenceElement(2));
        describe(sequenceElement(1L << 35), sequenceElement(1L << 35), sequenceElement(0));
        describe(sequenceElement(3, -2), sequenceElement(3, -2), sequenceElement(3, 1));
        describe(sequenceElement(), sequenceElement(), dereferenceElement());
        describe(dereferenceElement(), dereferenceElement(), sequenceElement());
        System.out.println(sequenceElement() == sequenceElement());
        System.out.println(dereferenceElement() == dereferenceElement());
        invalidFactories();

        UnionLayout data = unionLayout(JAVA_INT.withName("value"),
                sequenceLayout(4, JAVA_BYTE).withName("bytes")).withName("data");
        StructLayout row = structLayout(JAVA_SHORT.withName("code"), paddingLayout(2),
                data, JAVA_LONG.withName("id")).withName("row");
        SequenceLayout rows = sequenceLayout(3, row).withName("rows");
        MemoryLayout root = structLayout(JAVA_LONG.withName("prefix"), rows);
        path(root);
        path(root, groupElement(1));
        path(root, groupElement("prefix"));
        path(row, groupElement(1));
        path(row, groupElement("id"));
        path(data, groupElement("bytes"));
        path(data, groupElement(1));
        path(rows, sequenceElement(2), groupElement("id"));
        path(root, groupElement("rows"), sequenceElement(2),
                groupElement("data"), groupElement("bytes"), sequenceElement(3));
        path(root, groupElement(1), sequenceElement(),
                groupElement(2), groupElement(1), sequenceElement());
        System.out.println(root.select(groupElement("rows"), sequenceElement()) == row);
        path(sequenceLayout(0, JAVA_INT), sequenceElement());
        path(sequenceLayout(Long.MAX_VALUE, JAVA_BYTE), sequenceElement(Long.MAX_VALUE - 1));
        path(structLayout(JAVA_BYTE.withName("x"), JAVA_BYTE.withName("x")), groupElement("x"));
        path(JAVA_BYTE);
        path(paddingLayout(3));

        path(root, groupElement("missing"));
        path(root, groupElement(1L << 32));
        path(root, sequenceElement());
        path(rows, groupElement(0));
        path(rows, sequenceElement(3));
        path(rows, sequenceElement(0, 1));
        path(rows, dereferenceElement());
        path(JAVA_LONG, groupElement("id"));
        path(root, groupElement(0), groupElement("id"));
        path(rows, (PathElement) null);
        path(rows, (PathElement[]) null);
    }
}
