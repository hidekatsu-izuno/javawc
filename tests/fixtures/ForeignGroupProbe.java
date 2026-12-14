import java.lang.foreign.Arena;
import java.lang.foreign.GroupLayout;
import java.lang.foreign.MemoryLayout;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.StructLayout;
import java.lang.foreign.UnionLayout;
import java.util.List;
import static java.lang.foreign.MemoryLayout.*;
import static java.lang.foreign.ValueLayout.*;

public class ForeignGroupProbe {
    private static void attempt(Runnable action) {
        try {
            action.run();
            System.out.println("ok");
        } catch (RuntimeException ex) {
            System.out.println(ex.getClass().getName());
        }
    }

    private static void describe(GroupLayout g) {
        System.out.println(g.byteSize() + " " + g.byteAlignment() + " " + g.name().orElse("-")
                + " " + g.memberLayouts().size() + " " + g);
    }

    private static void compare(GroupLayout a, Object b) {
        boolean equal = a.equals(b);
        System.out.println(equal + " " + ((Object) a).equals(b) + " "
                + (b != null && b.equals(a)) + " " + (!equal || a.hashCode() == b.hashCode()));
    }

    private static void bridges(GroupLayout group) {
        GroupLayout named = group.withName("node").withByteAlignment(32);
        GroupLayout stripped = named.withoutName();
        describe(named);
        describe(stripped.withByteAlignment(group.byteAlignment()));
        MemoryLayout layout = group;
        MemoryLayout copy = layout.withByteAlignment(32).withName(new String("node"));
        System.out.println((copy instanceof GroupLayout) + " " + (copy instanceof StructLayout)
                + " " + (copy instanceof UnionLayout));
        compare(named, copy);
        compare(stripped, copy.withoutName());
        compare(group, group.withName(""));
        compare(group, group.withByteAlignment(32));
        compare(group, null);
        compare(group, "node");
        System.out.println((group.withoutName() == group) + " "
                + (group.withByteAlignment(group.byteAlignment()) == group)
                + " " + (group.memberLayouts() == group.memberLayouts()));
        attempt(() -> group.withName(null));
        attempt(() -> group.withByteAlignment(1));
        attempt(() -> layout.withByteAlignment(0));
        attempt(() -> named.withByteAlignment(12));
        attempt(() -> named.withByteAlignment(Long.MIN_VALUE));
    }

    private static void members() {
        MemoryLayout first = JAVA_INT.withName("key");
        MemoryLayout second = JAVA_BYTE.withName("key");
        MemoryLayout[] fields = {first, second};
        StructLayout record = structLayout(fields);
        UnionLayout choice = unionLayout(fields);
        fields[0] = JAVA_LONG;
        describe(record);
        describe(choice);
        for (GroupLayout g : new GroupLayout[] {record, choice}) {
            List<MemoryLayout> members = g.memberLayouts();
            System.out.println((members.get(0) == first) + " " + (members.get(1) == second));
            for (MemoryLayout member : members) System.out.println(member);
            attempt(() -> members.add(JAVA_BYTE));
            attempt(() -> members.set(1, JAVA_LONG));
            attempt(members::clear);
            bridges(g);
        }
        compare(record, structLayout(JAVA_INT.withName("key"), JAVA_BYTE.withName("key")));
        compare(record, structLayout(first, JAVA_BYTE));
        compare(choice, unionLayout(second, first));
        compare(structLayout(first), unionLayout(first));
        compare(structLayout(), unionLayout());
        compare(structLayout(first), first);

        StructLayout named = record.withByteAlignment(8).withName("記録(x)%");
        UnionLayout alternatives = choice.withName("").withByteAlignment(16);
        describe(named);
        describe(named.withoutName());
        describe(alternatives);
        describe(alternatives.withoutName());
        describe(structLayout(JAVA_BYTE, JAVA_INT_UNALIGNED));
        describe(unionLayout(record, JAVA_INT));
        describe(structLayout(paddingLayout(4), choice, sequenceLayout(2, JAVA_SHORT)));
        describe(unionLayout(paddingLayout(Long.MAX_VALUE), JAVA_LONG));
        describe(structLayout(sequenceLayout(0, JAVA_LONG), JAVA_BYTE));
        describe(structLayout());
        describe(unionLayout().withByteAlignment(1L << 40));
        System.out.println(record.scale(3, 4) + " " + named.scale(3, 4));
    }

    private static void invalid() {
        attempt(() -> structLayout((MemoryLayout[]) null));
        attempt(() -> unionLayout((MemoryLayout[]) null));
        attempt(() -> structLayout(JAVA_INT, null));
        attempt(() -> unionLayout((MemoryLayout) null));
        attempt(() -> structLayout(JAVA_BYTE, JAVA_INT, null));
        attempt(() -> structLayout(JAVA_BYTE, JAVA_INT));
        attempt(() -> structLayout(JAVA_INT, unionLayout(JAVA_LONG)));
        attempt(() -> structLayout(paddingLayout(Long.MAX_VALUE), JAVA_BYTE));
        attempt(() -> sequenceLayout(2, structLayout(JAVA_INT, JAVA_BYTE)));
    }

    private static void allocation() {
        StructLayout pair = structLayout(JAVA_INT, JAVA_INT, paddingLayout(8)).withByteAlignment(16);
        UnionLayout number = unionLayout(JAVA_LONG, JAVA_INT);
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment data = arena.allocate(pair, 3);
            MemorySegment alias = data.asSlice(16, number);
            alias.set(JAVA_LONG, 0, 1234L);
            System.out.println(data.byteSize() + " " + data.address() % 16 + " "
                    + alias.byteSize() + " " + data.get(JAVA_LONG, 16));
            System.out.println(arena.allocate(number).byteSize() + " " + arena.allocate(structLayout(), 4).byteSize());
            attempt(() -> data.asSlice(8, pair));
            attempt(() -> data.asSlice(48, number));
            StructLayout odd = structLayout(JAVA_INT, JAVA_BYTE);
            System.out.println(arena.allocate(odd).byteSize());
            attempt(() -> arena.allocate(odd, 1));
            attempt(() -> arena.allocate(number.withByteAlignment(16), 0));
            attempt(() -> arena.allocate(number, Long.MAX_VALUE));
        }
    }

    public static void main(String[] args) {
        members();
        invalid();
        allocation();
    }
}
