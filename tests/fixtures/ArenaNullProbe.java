public class ArenaNullProbe {
    static final class Cell {
        final int value;
        // A self-reference is required for the arena optimization.
        final Cell next;
        Cell(int value, Cell next) {
            this.value = value;
            this.next = next;
        }
    }

    // The only allocation can disappear during reachability analysis.
    static Cell unused() { return new Cell(42, null); }
    static int read(Cell cell) { return cell.value; }

    public static void main(String[] args) {
        try {
            System.out.println(read(null));
        } catch (NullPointerException expected) {
            System.out.println("caught null");
        }
    }
}
