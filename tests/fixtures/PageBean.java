package fixture;

public class PageBean {
    private int count = 4;
    private String label;
    private String order = "";
    public String getOrder() { return order; }
    public int getCount() { return count; }
    public void setCount(int value) { order += "C"; count = value; }
    public String getLabel() { return label; }
    public void setLabel(String value) { order += "L"; label = value; }
}
