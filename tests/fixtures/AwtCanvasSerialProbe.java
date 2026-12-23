import java.awt.*;
import java.awt.event.*;
import java.io.*;

public class AwtCanvasSerialProbe {
    static final class Board extends Canvas {
        private static final long serialVersionUID = 1L;
        int tag = 42;
    }

    static final class Listener implements MouseWheelListener, HierarchyListener,
            ComponentListener, Serializable {
        private static final long serialVersionUID = 1L;
        int count;
        public void mouseWheelMoved(MouseWheelEvent e) { count += e.getWheelRotation(); }
        public void hierarchyChanged(HierarchyEvent e) {}
        public void componentHidden(ComponentEvent e) {}
        public void componentShown(ComponentEvent e) {}
        public void componentMoved(ComponentEvent e) {}
        public void componentResized(ComponentEvent e) {}
    }

    static void write(ObjectOutputStream out) throws Exception {
        Canvas plain = new Canvas();
        Board board = new Board();
        board.setBounds(-3, 7, 71, 52);
        board.setName("board");
        board.setEnabled(false);
        board.setVisible(false);
        board.setIgnoreRepaint(true);
        board.setFocusable(false);
        board.setFocusTraversalKeysEnabled(false);
        board.setComponentOrientation(ComponentOrientation.RIGHT_TO_LEFT);
        board.setPreferredSize(new Dimension(82, 61));
        board.setMinimumSize(new Dimension(9, 8));
        board.setMaximumSize(new Dimension(170, 160));
        board.setForeground(Color.RED);
        board.setBackground(Color.BLUE);
        board.setFont(new Font("Dialog", Font.BOLD, 13));
        Listener listener = new Listener();
        board.addComponentListener(listener);
        board.addHierarchyListener(listener);
        board.addMouseWheelListener(e -> {});
        board.addMouseWheelListener(listener);
        BorderLayout layout = new BorderLayout(5, 4);
        layout.addLayoutComponent(board, BorderLayout.CENTER);
        layout.addLayoutComponent(plain, BorderLayout.PAGE_START);
        layout.addLayoutComponent(plain, BorderLayout.EAST);
        out.writeObject(layout);
        out.writeObject(board);
        out.writeObject(plain);
        out.writeObject(listener);
        out.writeObject(ComponentOrientation.RIGHT_TO_LEFT);
        out.writeObject(ComponentOrientation.LEFT_TO_RIGHT);
        out.writeObject(ComponentOrientation.UNKNOWN);
    }

    static void read(ObjectInputStream in) throws Exception {
        BorderLayout layout = (BorderLayout) in.readObject();
        Board board = (Board) in.readObject();
        Canvas plain = (Canvas) in.readObject();
        Listener listener = (Listener) in.readObject();
        if (layout.getLayoutComponent(BorderLayout.CENTER) != board
                || layout.getLayoutComponent(BorderLayout.PAGE_START) != plain
                || layout.getLayoutComponent(BorderLayout.EAST) != plain
                || board.tag != 42 || board.getParent() != null || board.isDisplayable())
            throw new AssertionError("border references");
        if (board.isVisible() || board.isEnabled() || !board.getIgnoreRepaint() || board.isFocusable()
                || board.getFocusTraversalKeysEnabled() || !plain.isFocusable() || !plain.isVisible()
                || !plain.isEnabled() || !plain.getFocusTraversalKeysEnabled())
            throw new AssertionError("flags");
        if (!"board".equals(board.getName()) || !board.getBounds().equals(new Rectangle(-3, 7, 71, 52))
                || !board.getPreferredSize().equals(new Dimension(82, 61))
                || !board.getMinimumSize().equals(new Dimension(9, 8))
                || !board.getMaximumSize().equals(new Dimension(170, 160)))
            throw new AssertionError("bounds");
        if (!board.getForeground().equals(Color.RED) || !board.getBackground().equals(Color.BLUE)
                || !board.getFont().equals(new Font("Dialog", Font.BOLD, 13)))
            throw new AssertionError("appearance");
        if (board.getComponentListeners().length != 1 || board.getComponentListeners()[0] != listener
                || board.getHierarchyListeners().length != 1 || board.getHierarchyListeners()[0] != listener
                || board.getMouseWheelListeners().length != 1 || board.getMouseWheelListeners()[0] != listener)
            throw new AssertionError("listeners");
        if (in.readObject() != board.getComponentOrientation() || board.getComponentOrientation().isLeftToRight()
                || !board.getComponentOrientation().isHorizontal()
                || !((ComponentOrientation) in.readObject()).isLeftToRight()
                || in.readObject() != plain.getComponentOrientation())
            throw new AssertionError("orientation");
        board.setVisible(true);
        board.setEnabled(true);
        board.dispatchEvent(new MouseWheelEvent(board, MouseEvent.MOUSE_WHEEL, 0, 0,
                1, 2, 0, false, MouseWheelEvent.WHEEL_UNIT_SCROLL, 3, 2));
        System.out.println(listener.count);
    }

    public static void main(String[] args) throws Exception {
        if ("write".equals(args[0])) {
            try (ObjectOutputStream out = new ObjectOutputStream(new FileOutputStream(args[1]))) {
                write(out);
            }
        } else {
            try (ObjectInputStream in = new ObjectInputStream(new FileInputStream(args[1]))) {
                read(in);
            }
        }
    }
}
