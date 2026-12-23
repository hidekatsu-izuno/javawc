import java.awt.*;
import java.io.*;

public class AwtLayoutSerialProbe {
    static final class Cell extends GridBagConstraints {
        private static final long serialVersionUID = 1L;
        int tag = 99;
        Object marker = "cell";
    }

    static void write(ObjectOutputStream out) throws IOException {
        for (int align : new int[]{0, 1, 2, 3, 4, 19}) {
            FlowLayout flow = new FlowLayout(FlowLayout.CENTER, 7, -4);
            flow.setAlignment(align);
            flow.setAlignOnBaseline((align & 1) != 0);
            out.writeObject(flow);
        }
        out.writeObject(new GridLayout(0, 3, 7, 5));
        out.writeObject(new BorderLayout(9, 4));
        Cell cell = new Cell();
        cell.gridx = 2;
        cell.gridy = 3;
        cell.gridwidth = 4;
        cell.gridheight = 5;
        cell.weightx = 0.25;
        cell.weighty = 1.75;
        cell.fill = GridBagConstraints.HORIZONTAL;
        cell.anchor = GridBagConstraints.BASELINE_TRAILING;
        cell.insets = new Insets(1, 2, 3, 4);
        cell.ipadx = 6;
        cell.ipady = 7;
        out.writeObject(cell);
        out.writeObject(cell.insets);
        GridBagConstraints missing = new GridBagConstraints();
        missing.insets = null;
        out.writeObject(missing);
    }

    static void read(ObjectInputStream in) throws Exception {
        Panel host = new Panel(null);
        host.setSize(91, 24);
        Canvas child = new Canvas();
        child.setPreferredSize(new Dimension(13, 10));
        host.add(child);
        host.setComponentOrientation(ComponentOrientation.RIGHT_TO_LEFT);
        for (int align : new int[]{0, 1, 2, 3, 4, 19}) {
            FlowLayout flow = (FlowLayout) in.readObject();
            if (flow.getAlignment() != align || flow.getAlignOnBaseline() != ((align & 1) != 0)
                    || flow.getHgap() != 7 || flow.getVgap() != -4) throw new AssertionError("flow");
            if (align == FlowLayout.LEADING || align == FlowLayout.TRAILING) {
                host.setLayout(flow);
                host.doLayout();
                System.out.println(child.getX());
            }
        }
        GridLayout grid = (GridLayout) in.readObject();
        if (grid.getRows() != 0 || grid.getColumns() != 3 || grid.getHgap() != 7 || grid.getVgap() != 5)
            throw new AssertionError("grid");
        BorderLayout border = (BorderLayout) in.readObject();
        if (border.getHgap() != 9 || border.getVgap() != 4 || border.getLayoutComponent(BorderLayout.CENTER) != null)
            throw new AssertionError("border");
        Cell cell = (Cell) in.readObject();
        if (cell.insets != in.readObject() || cell.gridx != 2 || cell.gridy != 3
                || cell.gridwidth != 4 || cell.gridheight != 5 || cell.weightx != 0.25 || cell.weighty != 1.75
                || cell.anchor != GridBagConstraints.BASELINE_TRAILING || cell.fill != GridBagConstraints.HORIZONTAL
                || cell.ipadx != 6 || cell.ipady != 7 || !cell.insets.equals(new Insets(1, 2, 3, 4)))
            throw new AssertionError("constraints");
        Cell clone = (Cell) cell.clone();
        if (clone == cell || clone.insets == cell.insets || clone.tag != 99 || clone.marker != cell.marker)
            throw new AssertionError("clone");
        GridBagLayout bag = new GridBagLayout();
        bag.setConstraints(child, cell);
        cell.insets.top = 20;
        cell.tag = 11;
        Cell copy = (Cell) bag.getConstraints(child);
        if (copy.insets.top != 1 || copy.marker != cell.marker || copy.tag != 99)
            throw new AssertionError("stored constraints");
        GridBagConstraints missing = (GridBagConstraints) in.readObject();
        try {
            missing.clone();
            throw new AssertionError("null insets");
        } catch (NullPointerException expected) {}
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
