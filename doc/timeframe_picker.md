# Timeframe Picker

```mermaid
flowchart TB
  subgraph TF["Timeframe Picker"]
    tf_invalid[start > end]
  end

  subgraph DT["Datetime Picker"]
    dt_time_error["Time error: parse failure, updated on commit"]
    dt_external["External error"]
    dt_focus["Focus on time entry"]
    dt_exists["Exists: local date + time exists in timezone"]

    dt_external --> dt_dst_style["DST row: error style"]
    
    dt_not_focus{"NOT"}
    dt_not_exists{"NOT"}
    dt_error_or{"OR"}
    dt_style_and{"AND"}

    dt_focus --> dt_not_focus
    dt_exists --> dt_not_exists

    dt_external --> dt_error_or
    dt_not_exists --> dt_error_or
    dt_time_error --> dt_error_or

    dt_error_or --> dt_style_and
    dt_not_focus --> dt_style_and

    dt_style_and --> dt_time_style["Time row: error style"]


    dt_ambiguous["Date + time ambiguous"]
    dt_ambiguous --> dt_toggle["Show third row: earlier/later toggle"]
  end

  subgraph D["Date Picker"]
    d_focus["Focus on entry"]
    d_external["External error"]
    d_internal["Date is None (committed entry can't be parsed)"]

    d_not_focus{"NOT"}
    d_error_or{"OR"}
    d_style_and{"AND"}

    d_focus --> d_not_focus
    d_internal --> d_error_or
    d_external --> d_error_or

    d_not_focus --> d_style_and
    d_error_or --> d_style_and
    
    d_style_and --> d_style["Date row: error style"]
  end

  tf_invalid -->|"Applies only to end datetime"| dt_external
  dt_external --> d_external
```
