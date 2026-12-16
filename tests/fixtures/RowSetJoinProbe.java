import java.sql.*;
import java.util.Arrays;
import javax.sql.RowSet;
import javax.sql.rowset.*;

public class RowSetJoinProbe {
    static RowSetFactory factory;
    static CachedRowSet table(String table, int[] ids) throws Exception {
        CachedRowSet rows = factory.createCachedRowSet();
        RowSetMetaDataImpl m = new RowSetMetaDataImpl();
        m.setColumnCount(3);
        m.setColumnName(1, "id");
        m.setColumnType(1, Types.INTEGER);
        m.setColumnName(2, "group_id");
        m.setColumnType(2, Types.INTEGER);
        m.setColumnName(3, table + "_name");
        m.setColumnType(3, Types.VARCHAR);
        rows.setTableName(table);
        rows.setMetaData(m);
        for (int i = 0; i < ids.length; i++) {
            rows.afterLast();
            rows.moveToInsertRow();
            rows.updateInt(1, ids[i]);
            rows.updateInt(2, i % 2);
            rows.updateString(3, table + i);
            rows.insertRow();
            rows.moveToCurrentRow();
        }
        rows.beforeFirst();
        return rows;
    }

    static void matches() throws Exception {
        CachedRowSet rows = factory.createCachedRowSet();
        try { rows.getMatchColumnNames(); } catch(SQLException e) { System.out.println("missing names"); }
        try { rows.getMatchColumnIndexes(); } catch(SQLException e) { System.out.println("missing ids"); }
        rows.setMatchColumn(3);
        rows.getMatchColumnIndexes()[0] = 8;
        System.out.println(Arrays.toString(rows.getMatchColumnIndexes()));
        rows.setMatchColumn(new int[]{2, 1});
        System.out.println(Arrays.toString(rows.getMatchColumnIndexes()));
        try { rows.unsetMatchColumn(new int[]{2, 3}); } catch(SQLException e) { System.out.println("wrong columns"); }
        rows.unsetMatchColumn(new int[]{2, 1});
        rows.setMatchColumn(" id ");
        System.out.println(Arrays.toString(rows.getMatchColumnNames()));
        rows.setMatchColumn(new String[]{"id","name"});
        System.out.println(Arrays.toString(rows.getMatchColumnNames()));
        rows.unsetMatchColumn(new String[]{"id","name"});
        try { rows.setMatchColumn(-1); } catch(SQLException e) { System.out.println("negative"); }
        try { rows.setMatchColumn(" "); } catch(SQLException e) { System.out.println("blank"); }
    }

    static void join(int mode) throws Exception {
        CachedRowSet left = table("a",new int[]{1,2,3,2});
        CachedRowSet right = table("b", mode == 5 ? new int[]{1,2,4,2} : new int[]{2,1,2,4});
        JoinRowSet join = factory.createJoinRowSet();
        join.setJoinType(JoinRowSet.INNER_JOIN);
        try { join.setJoinType(JoinRowSet.LEFT_OUTER_JOIN); } catch(SQLException e) { System.out.println("unsupported"); }
        switch (mode) {
            case 0: join.addRowSet(left,1); join.addRowSet(right,1); break;
            case 1: join.addRowSet(left,"id"); join.addRowSet(right,"id"); break;
            case 2: join.addRowSet(new RowSet[]{left,right},new int[]{1,1}); break;
            case 3: join.addRowSet(new RowSet[]{left,right},new String[]{"id","id"}); break;
            case 4:
            case 5:
                left.setMatchColumn(new int[]{1,2});
                right.setMatchColumn(new int[]{1,2});
                join.addRowSet(left); join.addRowSet(right); break;
        }
        System.out.println(join.size()+"/"+join.getRowSets().size()+"/"+Arrays.toString(join.getRowSetNames()));
        System.out.println(join.getJoinType()+"/"+join.toCachedRowSet().size());
        ResultSetMetaData m=join.getMetaData();
        for(int i=1;i<=m.getColumnCount();i++) {
            System.out.println(m.getColumnName(i)+"/"+m.getColumnType(i)+"/"+m.getTableName(i));
        }
        join.beforeFirst();
        while(join.next()) System.out.println(join.getInt(1)+":"+join.getString(3)+":"+join.getString("b_name")+"/"+join.rowInserted());
        if(mode==1) System.out.println(join.getWhereClause());
    }

    public static void main(String[] args) throws Exception {
        factory=RowSetProvider.newFactory();
        matches();
        for (int mode=0;mode<6;mode++) join(mode);
    }
}
