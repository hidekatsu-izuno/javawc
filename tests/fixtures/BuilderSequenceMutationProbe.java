public final class BuilderSequenceMutationProbe implements CharSequence {
    final CharSequence target;
    final StringBuilder trace = new StringBuilder();
    final String text;
    final int fail;

    BuilderSequenceMutationProbe(CharSequence target, String text, int fail) {
        this.target = target;
        this.text = text;
        this.fail = fail;
    }

    public int length() { trace.append("L"); return text.length(); }
    public char charAt(int i) {
        trace.append(i).append('/').append(target.length()).append(',');
        if (i == fail) throw new IllegalStateException("stop");
        return text.charAt(i);
    }
    public CharSequence subSequence(int from, int to) { throw new AssertionError(); }

    static void run(boolean buffer, int capacity, String text, int fail, int mode) {
        String initial = mode == 7 ? "漢bcd" : "abcd";
        StringBuffer b = new StringBuffer(capacity).append(initial);
        StringBuilder a = new StringBuilder(capacity).append(initial);
        CharSequence target = buffer ? b : a;
        BuilderSequenceMutationProbe s = new BuilderSequenceMutationProbe(target, text, fail);
        try {
            switch (mode) {
                case 0:
                case 7: if (buffer) b.insert(1, s); else a.insert(1, s); break;
                case 1: if (buffer) b.insert(1, s, 1, 4); else a.insert(1, s, 1, 4); break;
                case 2: if (buffer) b.append(s); else a.append(s); break;
                case 3: if (buffer) b.insert(1, b); else a.insert(1, a); break;
                case 4: if (buffer) b.insert(0, b, 1, 3); else a.insert(0, a, 1, 3); break;
                case 5: if (buffer) b.insert(-1, s); else a.insert(-1, s); break;
                case 6: if (buffer) b.insert(1, s, 0, 9); else a.insert(1, s, 0, 9); break;
                case 8: if (buffer) b.insert(1, s, -1, 2); else a.insert(1, s, -1, 2); break;
                case 9: if (buffer) b.insert(1, s, 2, 1); else a.insert(1, s, 2, 1); break;
            }
        } catch (RuntimeException e) {
            System.out.print(e.getClass().getName() + ":" + e.getMessage() + " ");
        }
        System.out.println(mode + " " + s.trace + " " + target.toString().replace((char)0, '_')
                + " " + (buffer ? b.capacity() : a.capacity()));
    }

    public static void main(String[] args) {
        for (boolean buffer : new boolean[]{false, true}) {
            for (int cap : new int[]{4, 16}) {
                run(buffer, cap, "w漢yz", 2, 7);
                run(buffer, cap, "wxyz", -1, 8);
                run(buffer, cap, "wxyz", -1, 9);
                for (int mode = 0; mode <= 6; mode++) {
                    run(buffer, cap, "wxyz", -1, mode);
                    if (mode < 3) {
                        run(buffer, cap, "wxyz", 2, mode);
                        run(buffer, cap, "w漢yz", -1, mode);
                        run(buffer, cap, "w漢yz", 2, mode);
                    }
                }
            }
        }
    }
}
