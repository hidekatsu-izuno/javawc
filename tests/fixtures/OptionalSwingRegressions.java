import java.awt.Rectangle;
import java.awt.datatransfer.Clipboard;
import java.awt.datatransfer.DataFlavor;
import javax.accessibility.AccessibleHypertext;
import javax.swing.*;
import javax.swing.plaf.basic.BasicListUI;
import javax.swing.text.*;

public class OptionalSwingRegressions {
    // JDK-8393918
    static void clipboard() throws Exception {
        String literal = "<b>猫</b>&lt;";
        String markup = "<html><i>cat</i></html>";
        JList<String> list = new JList<>(new String[]{literal, markup});
        list.setUI(new BasicListUI());
        list.setSelectionInterval(0, 1);
        Clipboard clipboard = new Clipboard("local");
        list.getTransferHandler().exportToClipboard(list, clipboard, TransferHandler.COPY);
        String html = (String) clipboard.getData(
                new DataFlavor("text/html;class=java.lang.String"));
        if (!html.contains("<li>&lt;b&gt;猫&lt;/b&gt;&amp;lt;") || !html.contains("<li>" + markup)
                || !(literal + "\n" + markup).equals(clipboard.getData(DataFlavor.stringFlavor)))
            throw new AssertionError(html);
    }

    // JDK-8390296
    static void defaults() {
        UIDefaults defaults = UIManager.getDefaults();
        UIDefaults laf = UIManager.getLookAndFeelDefaults();
        Object key = new Object();
        laf.put(key, (UIDefaults.LazyValue) table -> { throw new AssertionError("loaded"); });
        try {
            if (!defaults.keySet().contains(key) || !defaults.containsKey(key))
                throw new AssertionError("missing look and feel key");
        } finally {
            laf.remove(key);
        }
        if (defaults.containsKey(key)) throw new AssertionError("removed key");
    }

    // JDK-8391985
    static void navigation() throws Exception {
        PlainDocument document = new PlainDocument();
        document.insertString(0, "x", null);
        View view = new PlainView(document.getDefaultRootElement());
        for (int direction : new int[]{SwingConstants.NORTH, SwingConstants.SOUTH}) {
            Position.Bias[] bias = new Position.Bias[1];
            if (view.getNextVisualPositionFrom(0, Position.Bias.Forward,
                    new Rectangle(), direction, bias) != -1)
                throw new AssertionError("detached view");
        }
    }

    // JDK-8380790
    static void listeners() throws Exception {
        JEditorPane pane = new JEditorPane("text/html", "<a href='a'>A</a>");
        AbstractDocument doc = (AbstractDocument) pane.getDocument();
        var context = pane.getAccessibleContext();
        AccessibleHypertext text = (AccessibleHypertext) context.getAccessibleText();
        int count = doc.getDocumentListeners().length;
        for (int i = 0; i < 5; i++) context.getAccessibleText();
        if (doc.getDocumentListeners().length != count)
            throw new AssertionError("document listeners accumulated");
        if (text.getLinkCount() != 1) throw new AssertionError("missing link");
        doc.remove(0, doc.getLength());
        if (text.getLinkCount() != 0) throw new AssertionError("stale link");
        pane.setDocument(pane.getEditorKit().createDefaultDocument());
        context.getAccessibleText();
        for (var listener : doc.getDocumentListeners())
            if (listener == text) throw new AssertionError("old document retained listener");
    }

    public static void main(String[] args) throws Exception {
        SwingUtilities.invokeAndWait(() -> {
            try {
                clipboard();
                defaults();
                navigation();
                listeners();
            } catch (Exception e) {
                throw new RuntimeException(e);
            }
        });
        System.out.println("PASS Swing regressions");
    }
}
