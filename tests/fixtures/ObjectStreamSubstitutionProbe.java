import java.io.*;

public class ObjectStreamSubstitutionProbe {
    enum Color { RED }

    static class Before implements Serializable {
        private static final long serialVersionUID = 1L;
        private Object writeReplace() { return new After(); }
    }

    static class After implements Serializable {
        private static final long serialVersionUID = 1L;
        String text = "field";
        private Object readResolve() { return "after-" + text; }
    }

    static class Output extends ObjectOutputStream {
        int strings;
        int others;
        Output(OutputStream out) throws IOException { super(out); }
        boolean enable(boolean on) { return enableReplaceObject(on); }
        protected Object replaceObject(Object o) throws IOException {
            if (o instanceof Before) throw new AssertionError();
            if (o instanceof String) {
                strings++;
                if (o.equals("erase")) return null;
                return "out-" + o;
            }
            others++;
            if (o.getClass() == Object.class) return "plain";
            return super.replaceObject(o);
        }
    }

    static class Input extends ObjectInputStream {
        int strings;
        int others;
        Input(InputStream in) throws IOException { super(in); }
        boolean enable(boolean on) { return enableResolveObject(on); }
        protected Object resolveObject(Object o) throws IOException {
            if (o instanceof After) throw new AssertionError();
            if (o instanceof String) {
                strings++;
                if (o.equals("out-drop")) return null;
                return "in-" + o;
            }
            others++;
            if (o instanceof byte[]) return "array";
            if (o instanceof Color) return "enum";
            return super.resolveObject(o);
        }
    }

    public static void main(String[] args) throws Exception {
        if (args.length != 0) {
            Output out = new Output(System.out);
            if (out.enable(true) || !out.enable(true)) throw new AssertionError();
            Object same = new Before();
            byte[] bytes = new byte[]{1, 2};
            Object[] graph = {same, same, bytes, bytes, Color.RED, Color.RED, new Object(),
                    "erase", "drop", "drop", null, String.class};
            out.writeObject(graph);
            out.writeObject(graph);
            out.writeInt(out.strings);
            out.writeInt(out.others);
            out.reset();
            if (!out.enable(false) || out.enable(false)) throw new AssertionError();
            out.writeObject("field");
            out.flush();
        } else {
            Input in = new Input(System.in);
            if (in.enable(true) || !in.enable(true)) throw new AssertionError();
            Object[] graph = (Object[])in.readObject();
            System.out.println(in.readObject() == graph);
            for (Object o : graph) System.out.println(o);
            System.out.println((graph[0] == graph[1]) + "/" + (graph[2] == graph[3]));
            System.out.println(in.readInt() + "/" + in.readInt());
            System.out.println(in.strings + "/" + in.others);
            if (!in.enable(false) || in.enable(false)) throw new AssertionError();
            System.out.println(in.readObject());
        }
    }
}
