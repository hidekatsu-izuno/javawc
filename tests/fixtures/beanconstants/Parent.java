package beanconstants;

import java.beans.BeanProperty;

public class Parent {
    @BeanProperty(enumerationValues={"Levels.LOWER", "beanconstants.Levels.UPPER"})
    public int getInherited() { return 0; }

    @BeanProperty(enumerationValues={"Levels.LOWER", "Levels.WRONG"})
    public int getInvalid() { return 0; }
}
