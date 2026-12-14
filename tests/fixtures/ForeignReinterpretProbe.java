import java.lang.foreign.Arena;
import java.lang.foreign.MemorySegment;
import java.util.Arrays;
import static java.lang.foreign.ValueLayout.*;

public class ForeignReinterpretProbe {
    private static void attempt(String label, Runnable action) {
        try {
            action.run();
            System.out.println(label + " ok");
        } catch (RuntimeException ex) {
            System.out.println(label + " " + ex.getClass().getName());
        }
    }

    private static void describe(String label, MemorySegment original, MemorySegment view, Arena arena) {
        System.out.println(label + " " + (view.address() == original.address()) + " " + view.byteSize()
                + " " + (view.scope() == arena.scope()) + " " + view.scope().isAlive() + " "
                + view.isReadOnly() + " " + view.isNative() + " " + (view == original));
    }

    private static void views() {
        // Every actual read/write stays in this live, independently owned allocation.
        try (Arena owner = Arena.ofConfined()) {
            MemorySegment root = owner.allocate(32, 8);
            MemorySegment shortView = root.asSlice(8, 4);
            MemorySegment expanded = shortView.reinterpret(16);
            describe("expanded", shortView, expanded, owner);
            describe("same", shortView, shortView.reinterpret(4), owner);
            describe("empty", shortView, shortView.reinterpret(0), owner);
            expanded.set(JAVA_INT, 8, 123);
            root.set(JAVA_INT, 12, 456);
            System.out.println(root.get(JAVA_INT, 16) + " " + expanded.get(JAVA_INT, 4));

            MemorySegment pointer = MemorySegment.ofAddress(shortView.address());
            MemorySegment alias = pointer.reinterpret(12);
            describe("address", shortView, alias, Arena.global());
            alias.set(JAVA_INT, 0, 77);
            System.out.println(Arrays.toString(expanded.asSlice(0, 12).toArray(JAVA_INT)));
            MemorySegment readOnly = shortView.asReadOnly().reinterpret(12);
            describe("read only", shortView, readOnly, owner);
            System.out.println(readOnly.asSlice(8).get(JAVA_INT, 0));
            attempt("write", () -> readOnly.set(JAVA_INT, 0, 1));

            Arena borrow = Arena.ofConfined();
            MemorySegment scoped = expanded.reinterpret(borrow, null);
            MemorySegment resized = readOnly.reinterpret(8, borrow, null);
            describe("scoped", expanded, scoped, borrow);
            describe("resized", readOnly, resized, borrow);
            scoped.set(JAVA_INT, 4, -17);
            System.out.println(resized.get(JAVA_INT, 4));
            borrow.close();
            System.out.println(scoped.scope().isAlive() + " " + expanded.scope().isAlive()
                    + " " + expanded.get(JAVA_INT, 4));

            // Closed views are used only to inspect scope and rebind metadata.
            attempt("closed source", () -> scoped.reinterpret(8));
            attempt("closed target", () -> expanded.reinterpret(borrow, null));
            attempt("closed cleanup", () -> expanded.reinterpret(4, borrow, s -> System.out.println("unexpected")));
            attempt("negative closed", () -> expanded.reinterpret(-1, borrow, null));
            describe("rebound", scoped, scoped.reinterpret(owner, null), owner);
            describe("rebound resized", resized, resized.reinterpret(4, owner, null), owner);
        }
    }

    private static void metadata() {
        MemorySegment zero = MemorySegment.NULL;
        describe("null", zero, zero.reinterpret(16), Arena.global());
        MemorySegment raw = MemorySegment.ofAddress(123);
        describe("raw", raw, raw.reinterpret(7), Arena.global());
        attempt("negative", () -> raw.reinterpret(-1));
        attempt("negative null arena", () -> raw.reinterpret(-1, null, null));
        attempt("null arena", () -> raw.reinterpret(null, null));
        MemorySegment heap = MemorySegment.ofArray(new byte[4]);
        attempt("heap", () -> heap.reinterpret(4));
        attempt("heap negative", () -> heap.reinterpret(-1));
        attempt("heap arena", () -> heap.reinterpret(Arena.global(), null));
        attempt("heap null arena", () -> heap.reinterpret(4, null, null));
    }

    private static void cleanup(String label, MemorySegment original, Arena arena, MemorySegment view) {
        describe(label, original, view, Arena.global());
        System.out.println("closing " + arena.scope().isAlive());
    }

    private static void callbacks(Arena arena) {
        try (Arena owner = Arena.ofConfined()) {
            MemorySegment source = owner.allocate(32).asSlice(3, 10).asReadOnly();
            source.reinterpret(arena, null);
            source.reinterpret(arena, view -> cleanup("first", source, arena, view));
            source.reinterpret(6, arena, null);
            source.reinterpret(0, arena, view -> cleanup("second", source, arena, view));
            source.reinterpret(13, arena, view -> cleanup("third", source, arena, view));
            System.out.println("before close");
            arena.close();
            attempt("second close", arena::close);
        }
    }

    private static void failures() {
        try (Arena owner = Arena.ofConfined()) {
            MemorySegment source = owner.allocate(8);
            Arena arena = Arena.ofConfined();
            RuntimeException last = new IllegalStateException("last");
            source.reinterpret(arena, ignored -> System.out.println("tail"));
            source.reinterpret(arena, ignored -> { throw new IllegalArgumentException("first"); });
            source.reinterpret(arena, ignored -> { throw last; });
            source.reinterpret(arena, ignored -> { throw new IllegalStateException("middle"); });
            source.reinterpret(arena, ignored -> { throw last; });
            try {
                arena.close();
                System.out.println("unexpected successful close");
            } catch (RuntimeException ex) {
                System.out.println("caught " + (ex == last) + " " + ex.getMessage());
                for (Throwable suppressed : ex.getSuppressed()) {
                    System.out.println(suppressed.getClass().getName() + " " + suppressed.getMessage());
                }
            }
            System.out.println("alive " + arena.scope().isAlive());
            attempt("failed second close", arena::close);
        }
    }

    private static void fatalCleanup() {
        try (Arena owner = Arena.ofConfined()) {
            MemorySegment value = owner.allocateFrom(JAVA_INT, 37);
            Arena arena = Arena.ofShared();
            AssertionError abort = new AssertionError("stop");
            value.reinterpret(arena, s -> System.out.println("unexpected cleanup"));
            value.reinterpret(arena, s -> { throw abort; });
            value.reinterpret(arena, s -> { throw new IllegalStateException("earlier"); });
            try {
                arena.close();
                throw new AssertionError();
            } catch (AssertionError error) {
                if (error != abort) throw error;
                System.out.println("abort " + error.getSuppressed().length + " " + arena.scope().isAlive());
            }
        }
    }

    private static void registry() {
        try (Arena live = Arena.ofShared()) {
            MemorySegment first = live.allocateFrom(JAVA_LONG, 81L);
            MemorySegment last;
            try (Arena temporary = Arena.ofConfined()) {
                temporary.allocate(12);
                temporary.allocate(16);
                last = live.allocateFrom(JAVA_LONG, 90L);
                temporary.allocate(8);
            }
            for (MemorySegment value : new MemorySegment[]{first, last}) {
                var restored = MemorySegment.ofAddress(value.address()).reinterpret(8);
                System.out.println("still live " + restored.get(JAVA_LONG, 0));
            }
        }
        MemorySegment permanent = Arena.global().allocateFrom(JAVA_INT, 12345);
        System.out.println("global " + MemorySegment.ofAddress(permanent.address()).reinterpret(4).get(JAVA_INT, 0));
    }

    // Outside allocation boundaries the host VM does not promise safe access.
    private static void guards() {
        if (!"JavaWC".equals(System.getProperty("java.vm.name"))) throw new AssertionError();
        try (Arena borrow = Arena.ofShared()) {
            MemorySegment raw;
            MemorySegment alias;
            try (Arena owner = Arena.ofConfined()) {
                MemorySegment source = owner.allocateFrom(JAVA_LONG, 16L);
                raw = MemorySegment.ofAddress(source.address());
                alias = raw.reinterpret(8, borrow, null);
                if (alias.get(JAVA_LONG, 0) != 16L) throw new AssertionError();
                attempt("too wide", () -> raw.reinterpret(9).get(JAVA_BYTE, 8));
                attempt("past end", () -> MemorySegment.ofAddress(source.address()+8).reinterpret(1).get(JAVA_BYTE, 0));
            }
            attempt("other owner", () -> alias.get(JAVA_LONG, 0));
            attempt("retired", () -> raw.reinterpret(8).get(JAVA_LONG, 0));
        }
    }

    public static void main(String[] args) {
        if (args.length != 0) {
            guards();
            return;
        }
        registry();
        views();
        metadata();
        callbacks(Arena.ofConfined());
        // OpenJDK's confined arena cleans its first resource before the stack.
        Arena preallocated = Arena.ofConfined();
        preallocated.allocate(1);
        callbacks(preallocated);
        callbacks(Arena.ofShared());
        failures();
        fatalCleanup();
    }
}
