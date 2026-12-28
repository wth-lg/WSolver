// Synthetic turn ranges in input order. Every fourth hand has half weight.
pub(super) const HANDS: [&str; 2] = [
    concat!(
        "2d6d9hAc:0.5,5c5h7sTc,4d5c9dJh,5c6c9c9d,7d8d8h9h:0.5,2d3h8dTs,3s6h7c9c,7dQcQsKc,",
        "2h4hJdJh:0.5,3c6s7cAd,2h4dJhQd,8d8s9hTh,3c8c9dJs:0.5,JhJsQcQd,8s9hJcQd,5c5h7s9s,",
        "3h9cQcQs:0.5,6d8cJdAd,QsKcKdAs,6cTsQcQd,4s6cQdAc:0.5,4d5h7sAs,6d7s9hJh,2h4h6c9s,",
        "4d9sJhQh:0.5,4s6h9cTs,4sTcQhKc,6d6s8sAs,3c4cTsKh:0.5,4s6cQdQs,4c4dJhAd,5c5d5s6d,",
        "6cTsQcKc:0.5,2s5d7cJs,6s9hTdQd,5s9c9dAs,2d9dQhQs:0.5,4cTdKsAc,5dTsQdAs,4c4d6s8d,",
        "3c6sJcQc:0.5,3h5hTcQc,5h8d9hQd,3c5d7d8s,3h4d7sAc:0.5,3h9cQsAd,4c8h8sKd,4c4h6dKc,",
        "2h4c8h8s:0.5,6c9sTcTs,4d7s8cJc,4s7cQhAd,3c6d7c8c:0.5,3h5d8dTc,4c5h5sKd,2d5cJdAd,",
        "3c3h6sTs:0.5,TsJcJdKs,3s4hJhAd,JcQcKcKd,6d7sQhKd:0.5,2h5sJsQh,6c8cTcJh,9sJdKsAc",
    ),
    concat!(
        "6hTcKhAs:0.5,5d6c7sQh,7s9dTcTh,4c8cKhAd,8d9sKdKh:0.5,5h7d9dKd,6cQsAdAs,6hTcJdKh,",
        "2d3h6cKd:0.5,5c8dJhJs,2s5c6sKs,3h9hQsAs,5s6h8sQs:0.5,5d9hTdJc,9h9sJcQs,TsJsKdAd,",
        "4c9dThKd:0.5,4d4h5s7c,3s4c8d8h,2h4c7c9d,2h3c4hQs:0.5,3c6c8s9c,2s3sJsAc,8sTcJhKd,",
        "3s7s9cTd:0.5,5hThQsAd,6h9sTdJd,3h6c6hAs,4d7c9c9d:0.5,2s4d5d9s,8s9cQdKs,4h7dQsKs,",
        "2d3h6d7s:0.5,4d9h9sAd,4h6hQdQh,3s5d8sAc,3c5cJdKd:0.5,2d5h7cTd,4c5sThAs,3h5cQcQh,",
        "3h4d9hJs:0.5,4dThJhQh,3s4h5d6s,2h4d7dKs,4s5c6cTs:0.5,2h9hJsAd,3h4c4h9h,6c7s8hJh,",
        "5d5s6sAs:0.5,4c6s8cAd,6c9cJcKc,2s4sJhQh,2d3s8d9c:0.5,4s6dQsKh,4s8hTcQd,2h4c8c9d,",
        "3c7d9cKd:0.5,3s4sQdAs,4c7dJdKh,6d6sThAc,3c5dThKc:0.5,5d6h8hAs,2h4s9hJs,2s6d6h8c",
    ),
];
