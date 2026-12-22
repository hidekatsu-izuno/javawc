import java.awt.*;
import java.awt.dnd.*;

public class AwtDragProbe {
    public static void main(String[] args) {
        System.out.println(DragSource.DefaultCopyDrop == null);
        System.out.println(DragSource.isDragImageSupported());
        try {
            DragSource.getDefaultDragSource();
        } catch (HeadlessException expected) {
            System.out.println("no drag source");
        }
        try {
            new DragSource();
        } catch (HeadlessException expected) {
            System.out.println("no new source");
        }
        try {
            new DropTarget();
        } catch (HeadlessException expected) {
            System.out.println("no drop target");
        }
        Panel parent = new Panel();
        Canvas child = new Canvas();
        parent.add(child);
        System.out.println(child.getDropTarget() == null && !child.isCursorSet());
        System.out.println(child.getCursor() == Cursor.getDefaultCursor());
        Cursor hand = Cursor.getPredefinedCursor(Cursor.HAND_CURSOR);
        parent.setCursor(hand);
        System.out.println(hand == child.getCursor() && !child.isCursorSet());
        child.setCursor(new Cursor(Cursor.TEXT_CURSOR));
        System.out.println(child.getCursor().getType() + " " + child.isCursorSet());
        child.setCursor(null);
        System.out.println(child.getCursor() == hand && hand == Cursor.getPredefinedCursor(Cursor.HAND_CURSOR));
        try {
            Cursor.getPredefinedCursor(-1);
        } catch (IllegalArgumentException expected) {
            System.out.println("invalid cursor");
        }
    }
}
