import java.awt.*;
import java.awt.datatransfer.*;
import java.awt.event.ActionEvent;
import java.io.*;

public class AwtClipboardProbe implements ClipboardOwner, FlavorListener {
    private final Clipboard board = new Clipboard("Private");
    private volatile int changes, losses;
    private Transferable first;
    public void flavorsChanged(FlavorEvent event) {
        if (event.getSource() == board) changes++;
    }
    public void lostOwnership(Clipboard clipboard, Transferable data) {
        if (clipboard == board && data == first) losses++;
    }
    public static void main(String[] args) throws Exception { new AwtClipboardProbe().test(); }

    private void test() throws Exception {
        System.out.println(board.getName() + " " + board.getAvailableDataFlavors().length);
        System.out.println(board.getContents(null) == null && !board.isDataFlavorAvailable(DataFlavor.stringFlavor));
        try {
            board.getData(DataFlavor.stringFlavor);
        } catch (UnsupportedFlavorException expected) {
            System.out.println(expected.getMessage());
        }
        board.addFlavorListener(this);
        board.getFlavorListeners()[0] = null;
        System.out.println(board.getFlavorListeners()[0] == this);
        first = new StringSelection("Hello 字");
        board.setContents(first, this);
        System.out.println(board.getContents(this) == first);
        board.getAvailableDataFlavors()[0] = null;
        for (DataFlavor flavor : board.getAvailableDataFlavors()) {
            System.out.println(flavor.getPrimaryType() + "/" + flavor.getSubType() + " "
                    + flavor.getRepresentationClass().getName() + " " + flavor.isFlavorTextType());
            Reader reader = flavor.getReaderForText(first);
            System.out.println(reader.read());
            reader.close();
        }
        DataFlavor text = new DataFlavor(String.class, "Text");
        System.out.println(board.isDataFlavorAvailable(text) + " " + board.getData(text));
        System.out.println(text.match(DataFlavor.stringFlavor) && text.hashCode() == DataFlavor.stringFlavor.hashCode());
        DataFlavor copy = (DataFlavor)text.clone();
        copy.setHumanPresentableName("Copy");
        System.out.println(copy.equals(text) && text.getHumanPresentableName().equals("Text"));
        for (DataFlavor flavor : new DataFlavor[]{text, DataFlavor.imageFlavor, DataFlavor.plainTextFlavor,
                DataFlavor.javaFileListFlavor, DataFlavor.fragmentHtmlFlavor}) {
            String encoded = SystemFlavorMap.encodeDataFlavor(flavor);
            DataFlavor roundTrip = SystemFlavorMap.decodeDataFlavor(encoded);
            System.out.println(SystemFlavorMap.isJavaMIMEType(encoded) && roundTrip.equals(flavor));
        }
        System.out.println(SystemFlavorMap.decodeJavaMIMEType("not encoded") == null);
        System.out.println(!DataFlavor.fragmentHtmlFlavor.equals(DataFlavor.allHtmlFlavor));
        try {
            board.getData(DataFlavor.imageFlavor);
        } catch (UnsupportedFlavorException expected) {
            System.out.println(expected.getMessage());
        }
        board.setContents(new StringSelection("Second"), null);
        for (int i = 0; i < 200 && (losses == 0 || changes == 0); i++) Thread.sleep(5);
        System.out.println(board.getData(text) + " " + changes + " " + losses);
        board.removeFlavorListener(this);
        System.out.println(board.getFlavorListeners().length);
        board.setContents(null, null);
        System.out.println(board.isDataFlavorAvailable(text));
        ActionEvent e = new ActionEvent(board, ActionEvent.ACTION_PERFORMED, "paste", 45L, 3);
        System.out.println(e.getWhen() + " " + e.getActionCommand() + " " + e.getModifiers());
        try {
            Toolkit.getDefaultToolkit().getSystemClipboard();
        } catch (HeadlessException expected) {
            System.out.println("headless");
        }
    }
}
